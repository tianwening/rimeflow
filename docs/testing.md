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
| macOS RimeFlow 固定签名完整构建回归（2026-12-29） | `xcodebuild clean` + `RIMEFLOW_BUILD=1 ARCHS='arm64 x86_64' RIMEFLOW_SIGN_IDENTITY='RimeFlow Stable Signing' RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db" RIMEFLOW_MACOS_SIGNING_CERT_SHA1='f22e2c9b378da2f66315b4c3310a65e03bbe02f3' make package`、重新清理旧未跟踪版本包后 `make archive` | 通过 | 旧 `package/RimeFlow.pkg` 存在时修复后的 `.PHONY` 包目标仍真实重签并覆盖（修复前该目标会被跳过并留下旧 ad-hoc app）；`RimeFlow.app` 通用 `x86_64 arm64`、`flags=0x0(none)`、`Authority=RimeFlow Stable Signing`、CDHash `679131e569bdb75d8ca9b2211d7f23e8e1604df1`，DR 为 `identifier "io.github.tianwening.inputmethod.RimeFlow" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`；内嵌 `librimeflow_sync_core.dylib` 通用 `x86_64 arm64`、`flags=0x0(none)`、同 Authority、CDHash `626ff84f9d60da95f850d61f12610073aeb826c7`、DR `identifier "librimeflow_sync_core" and certificate leaf = H"f22e...`；`codesign --verify --deep --strict`、`scripts/verify-macos-app.sh`、`RimeFlow --help` 均通过；`RimeFlow-1.1.2.pkg` 55,849,618 bytes，SHA-256 `96f8a05ea3bc880b093cf2bfbeea1fe5887bb6cc6b5d5a694a45fff77a1016a4`，`shasum -a 256 -c RimeFlow-1.1.2.pkg.sha256` 通过，外层 PKG 无签名（预期）；本机未设置 `RIMEFLOW_SPARKLE_EDDSA_KEY_FILE`，`make_archive` 跳过 Appcast 生成；未安装新包、未改动系统已安装应用 |
| macOS RimeFlow 分架构纯单架构构建（2026-12-30） | 在 `clients/macos` 下执行 `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer RIMEFLOW_BUILD=1 RIMEFLOW_SIGN_IDENTITY='RimeFlow Stable Signing' RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db" RIMEFLOW_MACOS_SIGNING_CERT_SHA1='f22e2c9b378da2f66315b4c3310a65e03bbe02f3' RIMEFLOW_REQUIRE_SYNC_CORE=1 RIMEFLOW_RIME_ICE_DIR="$PWD/../../build/resources/rime-ice" make archive`；随后分别运行 `MACOS_REQUIRED_ARCHS=arm64\|x86_64 scripts/verify-macos-app.sh`、`codesign --verify --deep --strict`、`pkgutil --expand-full` 载荷校验、`install-macos.sh --pkg ... --dry-run` 以及临时目录中的 `make_archive` Appcast 签名测试 | 通过 | 两个 App 各含 13 个 Mach-O，裁剪前 12 个为 universal，签名前全部裁剪为 arm64 或 x86_64；产出 `RimeFlow-1.1.2-arm64.pkg`（68,706,289 bytes，SHA-256 `fc539415f19298440daebbd5404e31f32a426b60950a000b8512b4a3330d6f5a`）和 `RimeFlow-1.1.2-x86_64.pkg`（69,014,693 bytes，SHA-256 `b7b5ec8fc7b0440f1a0e16f1d550ed70ca83e6463ba2f966bbbafb99d4520ec9`）；包内 `SUFeedURL`、`postinstall` 架构守卫和 `appcast-<arch>.xml` 均匹配；本地 Sparkle 私钥生成的 appcast 通过 `sign_update --verify`。未执行管理员安装，未在 Intel 实机运行 x86_64。 |
| macOS RimeFlow 内置/用户皮肤隔离与 7 候选默认值（2026-12-30，最终方案） | `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer RIMEFLOW_BUILD=1 RIMEFLOW_ARCHS=arm64 MACOS_ARCH=arm64 RIMEFLOW_SIGN_IDENTITY='RimeFlow Stable Signing' RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db" RIMEFLOW_MACOS_SIGNING_CERT_SHA1='f22e2c9b378da2f66315b4c3310a65e03bbe02f3' RIMEFLOW_REQUIRE_SYNC_CORE=1 RIMEFLOW_RIME_ICE_DIR="$PWD/build/resources/rime-ice" make -C clients/macos package`；`DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer RIMEFLOW_BUILD=0 ARCHS=arm64 make -C clients/macos debug`；`bash clients/macos/scripts/verify-theme-store.sh`（53 PASS）；`bash clients/macos/scripts/verify-theme-rime.sh`；`verify-macos-app.sh`、`codesign --verify --deep --strict`、`pkgutil --expand-full`、`install-macos.sh --pkg clients/macos/package/RimeFlow-arm64.pkg --dry-run`、`shasum -a 256 -c RimeFlow-arm64.pkg.sha256` | 通过（构建、签名、上游兼容构建、隔离存储与 librime 配置/会话）；系统安装后的真实菜单、面板、候选窗与重启持久化待人工授权 | 该行取代此前基于 `UserDefaults` 的皮肤偏好流程；当前外观模式、皮肤与排版全部从 `rimeflow.yaml`/Rime custom YAML 读取。RimeFlow 皮肤配置独立保存在 `data/squirrel-rimeflow.yaml`，仅在 RimeFlow 构建时写入包内 `squirrel.yaml`；`RIMEFLOW_BUILD=0` 的 Debug 构建通过，产物 `Squirrel.app` 的 `squirrel.yaml` 与上游 `data/squirrel.yaml` 字节一致（仍为 `native`/`stacked`）。RimeFlow 产物 `RimeFlow-arm64.pkg`（68,823,882 bytes，SHA-256 `bd5661858d5110f817199f2c4dbffcfbd45be68e079398ac074f86449312fb22`，`.sha256` 与 dry-run 通过）；App CDHash `d6ead0da2c307cb3685e4fa735bfcca2073e25e6`、内嵌 Sync Core CDHash `5aa583c923ca7544a7ad4b830971f9f04958949b`，均为 arm64、`Authority=RimeFlow Stable Signing`、DR 绑定 `f22e2c9b378da2f66315b4c3310a65e03bbe02f3`。包内 `squirrel.yaml` 与 `data/squirrel-rimeflow.yaml` 一致（SHA-256 `1cb3efef21fa906edc3b75dc7427c3396d71b298cc1ba350705fdf11e0db5059`），含 5 组浅深皮肤（10 个 `rimeflow_*` scheme）、默认 `rimeflow_ink_light/dark`、`candidate_list_layout: linear`；`default.yaml` 为 `page_size: 7`。`verify-theme-store.sh` 53 项通过：内置皮肤只读且不可删除、用户主题只写 `~/Library/RimeFlow/themes`、原子写入限制在用户目录、拒绝符号链接与伪造源路径、清理用户配置中的内置 scheme ID 覆盖与失效 include、保留未知字段/嵌套 patch/注释、损坏主题与配置不改内置文件、内置 `squirrel.yaml` 哈希不变。`verify-theme-rime.sh` 使用包内 librime 1.19.0 验证默认 7 候选、用户主题 `__include` + 9 候选、损坏 `squirrel.custom.yaml` 回退到内置主题；`rime_ice` 会话页大小和候选数分别匹配 7/9。未执行管理员安装，未验证系统安装后的真实菜单、管理面板、候选窗和重启持久化。 |
| macOS RimeFlow 签名守卫 | `make -C clients/macos -n package RIMEFLOW_BUILD=1`（无签名变量）、显式 `RIMEFLOW_ALLOW_UNSIGNED=1` | 通过 | 缺少 `RIMEFLOW_SIGN_IDENTITY`/`DEV_ID` 时 Makefile 以 `RIMEFLOW_BUILD=1 requires RIMEFLOW_SIGN_IDENTITY (or DEV_ID)` 退出码 2 失败，不再静默产出 ad-hoc 包；仅显式 `RIMEFLOW_ALLOW_UNSIGNED=1` 才进入未签名验证构建并打印警告 |
| macOS PKG 载荷与 arm64 冒烟 | `pkgutil --expand-full` + `codesign --verify --deep --strict` + `<app> --help` + `spctl --assess` | 通过 | 两个 PKG 外层无签名（预期）；内部应用为 81 MB、含 63 MB `SharedSupport`、OpenCC 1.4 和两个 `.gram`；`x86_64 arm64` 通用；`Authority=RimeFlow Stable Signing`、`flags=0x0(none)`、无 Team ID；arm64 上 `--help` 实际加载并链接 `librime 1.19.0`；`spctl` exit 3 拒绝（未受系统信任，预期）；Rosetta 不可用，未做 x86_64 运行态验证 |
| macOS RimeFlow PKG 安装脚本与签名 | 解包 `RimeFlow-1.1.2.pkg` 检查 `PackageInfo`、`postinstall`、`codesign` | 通过 | 安装位置 `/Library/Input Methods`，`app_name="RimeFlow"` 已烘焙进 `postinstall`，不会回退到 `Squirrel.app` 或 kill Squirrel；designated requirement 为 `identifier "io.github.tianwening.rimeflow.inputmethod" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`；CDHash `c2bb165a28ba9ce86b7677ec2d18885ba247e4e3`；`codesign --verify --deep --strict` 通过 |
| macOS RimeFlow 品牌包安装、输入与注销重登回归 | 以管理员授权运行 `scripts/install-macos.sh --pkg /tmp/rf-mac-ci/rimeflow-macos-signed/RimeFlow-1.1.2.pkg`，检查签名/图标/TIS/系统设置，在内建屏 TextEdit 中做 RimeFlow 与官方 Squirrel 的 `nihao`→`你好`，再执行一次干净的退出登录与重新登录 | 通过（安装、注销重登与运行态）；全新安装首次自动注册/Gatekeeper 交互待验 | CI run `52466292438` 的 `RimeFlow-1.1.2.pkg`（54,735,757 bytes，SHA-256 `8c430adeac951dc724dbd596f1572fb9e5c69dbb97fb9b4fa7e2cbdde3f95e11`）安装退出 0；`/Library/Input Methods/RimeFlow.app` 的 `CFBundleVersion=1.1.2`、`CFBundleIdentifier=io.github.tianwening.inputmethod.RimeFlow`、`CFBundleIconFile=RimeFlow.icns`，含 `RimeFlow.icns`/`rimeflow.pdf` 且无上游图标；`codesign --verify --deep --strict`、固定 leaf、DR、`verify-macos-app.sh` 通过；安装后需手动执行一次 `RimeFlow --register-input-source` 并拉起应用（`imklaunchagent` 首次报 `status=-50`），随后 TIS 列出 `.Hans` 已启用且被选中；内建屏 TextEdit 中 RimeFlow 与官方 Squirrel 均真实输入 `nihao`，候选窗首项为「你好」，提交文本严格为 `U+4F60 U+597D`；菜单栏显示新「文」图标。干净注销重登后，TIS 仍保留 `RimeFlow.Hans enabled=true`，系统设置「输入法 → 编辑…」实际列出 `ABC`、`鼠须管`、`流韵输入法（简体）`；未执行注册/启用命令或手动启动，切到 RimeFlow 并在首次真实按键时由系统按需拉起，候选「你好」→提交严格 `你好`，官方 Squirrel 同轮输入也通过，两进程共存；与注销前 35 文件基线相比，仅 `luna_pinyin.userdb` 正常 LevelDB 落盘/轮转，YAML 配置与 `sync/` 哈希未变。PKG 外层无签名，`spctl` 对包和自签应用均拒绝（预期）；本地包无 quarantine，Gatekeeper 图形提示、全新安装后首次自动注册与升级后 TCC/Keychain 继承仍待验证 |
| macOS 产物门禁脚本 | `scripts/verify-macos-app.sh <app> <bundle-id>` | 通过 | 对 Squirrel 和 RimeFlow 两个应用均通过：校验架构、librime `1.19.0`、OpenCC/词频资源、输入源 ID、连接名、标准安装目录、无旧注册路径；RimeFlow 额外确认没有上游 Sparkle key，图标元数据指向 RimeFlow 且含 `RimeFlow.icns`/`rimeflow.pdf`、不含上游图标 |
| macOS `add_data_files` 幂等性 | 在干净工程状态连续运行两次 `package/add_data_files`，比较 SHA-256 并检查 PBX 对象 ID 唯一性 | 通过 | 首次登记缺失资源，二次运行输出 “found” 且工程文件哈希不变；重复对象定义 0 个；修复了上游 1.1.2 的 `detenele`/`terra_pinyin_12345` 重复 ID 和旧脚本固定递增 ID 冲突 |
| macOS 隔离 Rime 部署 | `rime_deployer --build <临时 user_dir> <app>/Contents/SharedSupport <临时 staging>` | 通过 | 对 Squirrel 和 RimeFlow 包内 `SharedSupport` 均生成 `luna_pinyin.prism.bin`、`reverse.bin`、`table.bin`、`schema.yaml` 与 `stroke.*`；未读写 `~/Library/Rime` 或创建 `~/Library/RimeFlow`，说明包内 librime/OpenCC/插件共享数据可用 |
| macOS 通用 Sync Core 与 Swift FFI | `scripts/verify-macos-ffi.sh` | 通过 | 生成 `librimeflow_sync_core.a` 与 `.dylib`，均为 `x86_64 arm64`；arm64 静态/动态探针实际输出 `abi=1 version=0.1.0 echo=0.1.0 written=6`；x86_64 静态/动态链接均通过，dylib install name 为 `@rpath/librimeflow_sync_core.dylib`，无本机构建路径 |
| Windows 固定签名与 Weasel 打包 | 真实 Windows 11 主机运行 `generate-windows-cert.ps1`、`sign-windows-artifacts.ps1`、`package-windows-weasel.ps1` 及 `signtool verify`/篡改检查 | 通过 | 生成生产证书 SHA-1 `495491888456310D5F086EE86472320A28D8508E`（SHA-256 `44333AC37481FD263606B604E4B43403ACC2FC9630794F9D201F051CCD67FE92`，有效期至 2046-12-28）；7 个 Weasel 自有 EXE/DLL 与最终安装包均由该证书签名；重复签名/重新打包文件哈希变化而签名者不变；篡改后 `HashMismatch`；PFX 路径签名后 `Cert:\CurrentUser\My` 无残留；`signtool verify /pa` 仅因自签名根未受信任而失败（预期）；第三方 `rime.dll`/`WinSparkle.dll`/`7z`/`curl` 保持未签名 |
| Windows 安装、TSF 与卸载恢复 | 在 Windows 11 上线执行签名安装包 `/S /NORESTART`、签名校验、`ime-runtime-test.ps1`、卸载并恢复官方 0.18.0 备份 | 通过（含上游残留说明） | 安装退出码 0；安装目录（`D:\Software\weasel-0.18.0`）及 `System32`/`SysWOW64` 的 Weasel DLL 哈希与构建输出一致、签名者匹配；签名版真实输入 `nihao` 上屏 `你好`（`ime-runtime-test-signed-result-2-20261228.json`）；卸载退出码 0，注册表/进程/系统 DLL 清理，但上游卸载仍留下 `data` 目录且 TIP 键因 `Microsft` 拼写缺陷残留；随后官方 0.18.0 备份恢复，所有哈希和语言配置核对通过。先前官方恢复状态的 `ime-runtime-test-result-4.json` 也通过；后续两次自动化复测仅因 `foreground_ok=false` 未发送按键，不是输入法报错 |
| Windows signed CI 产物实机复验 | 下载 run `52324039182` 的 `rimeflow-weasel-signed` 与 `rimeflow-weasel-signing-report`，在 Windows 11 执行安装、签名/哈希核对、TSF 输入、卸载和官方 0.18.0 恢复 | 通过（含上游残留说明） | 安装包 `weasel-0.18.0.1.f5941e0-installer.exe` 13,159,440 bytes，SHA-256 `f460ba3169a3d7e98299913b75fe8fd83aa4a94fd4a519b91e4eebcf05f2fccd` 与 CI 报告一致；Authenticode 签名者 `CN=RimeFlow Stable Signing, O=RimeFlow`（`495491888456310D5F086EE86472320A28D8508E`；自签根未信任故状态 `UnknownError`，预期）；静默安装退出码 0，5 个安装 EXE/DLL 与 `System32`/`SysWOW64` 的 `weasel.dll` 均为固定证书签名；TSF 真实输入 `nihao`→`你好`；卸载退出码 0（复现上游 `data`/TIP 键残留）；官方恢复 12/12 项检查通过；原版恢复后选中 Weasel TIP 的 TSF 冒烟 `nihao`→`你好` 通过，语言列表恢复为原始两项（微软拼音 + Weasel） |
| Windows 品牌图标构建、安装与 TSF 回归 | CI run `52464474667`（`cd285db`，`rimeflow_build=true`、`require_signing=true`）；Windows 11 上以 `/S /NORESTART` 覆盖安装并用交互会话 1 的 WinForms 文本框做真实输入 | 通过（安装、签名、TSF 输入与内置图标资源）；任务栏/托盘可见截图待验 | `rc.exe` 四个模块与 NSIS 构建通过；`weasel-0.18.0.4.a0e70af-installer.exe` 13,183,248 bytes，SHA-256 `2ea47099a44f5789e57ba16d98aea9ef0478cdf20d2b39e14077318d1df1bf6c`，复制到 Windows 后哈希一致；安装退出码 0，`WeaselServer.exe`/`WeaselDeployer.exe`/`WeaselSetup.exe`、`System32\weasel.dll`、`SysWOW64\weasel.dll` 均已替换为 `CN=RimeFlow Stable Signing` 签名版本（自签根未受信任，`UnknownError` 预期）；真实按键 `nihao` 时出现可见 `WeaselPanel` 候选窗（首项「你好」），空格提交后文本框严格等于 `你好` 且候选窗关闭；从已安装 EXE/DLL 提取的图标资源实际为新「文」、`A`、`全`、`半`、沙漏，安装器关联图标为「文」；`C:\Users\Jerry\Documents\Rime` 原自定义配置哈希不变、用户词库仍在（仅 Rime 正常更新版本/构建时间缓存）。用户配置 `display_tray_icon=false` 且任务栏处于隐藏/全屏状态，未获得托盘/任务栏可见截图；未修改用户配置 |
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
- macOS 品牌图标签名包与 Windows 品牌图标签名包均已安装并完成真实输入：macOS 内建屏 TextEdit 中 RimeFlow 与官方 Squirrel 均 `nihao`→`你好`，且干净注销重登后 RimeFlow 输入源保留、系统设置可见、首次按键时由系统按需拉起并再次输入通过；Windows 交互会话 1 中出现可见 `WeaselPanel` 并 `nihao`→`你好`。仍待验证：macOS 全新安装后首次自动注册、Gatekeeper 图形提示与升级后 TCC/Keychain 继承；Windows 带 MOTW 的 SmartScreen 交互点击、重启后 TSF 持久化、托盘/任务栏现场截图、独立 RimeFlow CLSID/TSF 标识与原版共存安装。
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
| Windows SmartScreen、重启持久化、独立 RimeFlow 标识共存、托盘/任务栏可见图标 | 部分通过 | 新品牌包已安装并通过 TSF 真实输入与内置图标资源核对；SCP 副本无 `Zone.Identifier`，安装过程中观察到 `smartscreen.exe` 进程启动但无交互提示，带 MOTW 的点击路径未复测；未重启复验；当前 Weasel 仍使用上游 CLSID/注册表，独立标识和原版共存安装待 Phase 1；用户 `display_tray_icon=false`，未修改配置，托盘/任务栏未取得可见截图 |
| macOS 安装、输入源启用、注销重登、Gatekeeper 提示、更新后的权限继承 | 部分通过 | 新品牌包已安装、签名/DR/严格校验及资源门禁通过；TIS 中 RimeFlow `.Hans` 已启用且选中，系统设置列出「流韵输入法（简体）」，已在内建屏 TextEdit 中与官方 Squirrel 分别完成 `nihao`→`你好`；干净注销重登后输入源保持，未手动注册/启动，首次真实按键时系统按需拉起并再次输入通过，配置与同步数据哈希未变；但安装收尾首次使用仍需手动注册/拉起，Gatekeeper 图形提示、升级后 TCC/Keychain 与全新安装首次自动注册仍未验证 |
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
`RimeFlow.app` 品牌图标签名包已系统安装并保留官方 Squirrel 共存；内建屏 TextEdit 中
RimeFlow 与官方 Squirrel 均已真实输入 `nihao`→`你好`。干净注销/重新登录后，RimeFlow
输入源保持启用、系统设置可见，未手动注册或启动，首次真实按键时由系统按需拉起并再次
输入通过。安装收尾后首次使用仍需手动注册并拉起应用；全新安装后的首次自动注册、
Gatekeeper/TCC/Keychain 行为待验。
Windows 11 实机完成了固定自签名、Weasel 本地构建、签名安装、TSF 真实输入
（`nihao`→`你好`）、卸载、上游残留记录与官方 0.18.0 完整恢复。公共
Rust 模块、服务端骨架、仓库完整性和依赖安全检查通过，macOS arm64/x86_64 通用 Sync Core
及其 Swift FFI 静态/动态与跨架构链接也已验证。该结论不代表 Windows SmartScreen/独立标识
共存、macOS 全新安装自动注册与升级权限继承、Android JNI、跨端同步、词库合并或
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

## 9. 安装/卸载生命周期回归（2026-12-29 补录）

本节记录第 4～6 节之后完成的安装/卸载硬化与实测；与旧包相关的更早记录保留为历史。

| 验证项 | 方法 | 状态 | 证据 / 限制 |
| --- | --- | --- | --- |
| Windows 新签名包与卸载器签名 | 生产证书经 `package-windows-weasel.ps1` 重打；NSIS `!uninstfinalize` 调 `scripts/signing/sign-windows-uninstaller.ps1` | 通过 | 安装包 `weasel-0.18.0.4.a0e70af-installer.exe` 12,541,480 bytes，SHA-256 `aefbb91d23fb029b1d97caccc8d0ed0fd3d4f69fbae5abde971cbaa014e93bf6`；7 个自有 EXE/DLL 与安装包均为 `CN=RimeFlow Stable Signing, O=RimeFlow`（自签根未信任故状态 `UnknownError`，预期）；安装后的 `uninstall.exe` 108,016 bytes、SHA-256 `64c2fcf509aa96e578d78232a6da1d0c7dd89aa6168ab906fb07a3f571112fec` 且同证书签名；NSIS 仅 4 个预期告警 |
| Windows 生命周期（升级→dry-run→卸载→重装） | `lifecycle-validate.ps1`（`lifecycle-result.json`） | 通过（`passed=true`） | 16:17:49–16:18:25：升级退出 0，文件哈希/签名一致、`data\preview` 消失、`data\opencc` 存在；卸载 dry-run 0 且不改状态；真实卸载 0，安装目录/HKLM `Rime\Weasel`/卸载项/Run/WER/系统 DLL/进程/开始菜单 0 文件/TSF TIP 全清理；重装退出 0 至 `C:\Program Files\Rime\weasel-0.18.0`，同样检查恢复、开始菜单 11 文件、TSF TIP 恢复；`RimeUserDir=C:\Users\Jerry\Documents\Rime` 与 72 稳定文件 manifest `ccfe54c2…` 在升级/卸载/重装均不变，`installation_id=c069ab5c-…` 不变，4 个 `.userdb` 目录仍在 |
| Windows 生命周期后的交互真实输入 | session 1 计划任务 + WinForms TextBox + `SendKeys.SendWait('nihao')` + 空格 | 通过 | `interactive-ime-result.json`：`passed=true`、`candidate_found=true`、`committed_text=你好`、`committed_ok=true`、`panel_after_commit=false`、`server_session=1`、`restoration_ok=true`；截图 `windows-install-ime-candidate.png`/`windows-install-ime-committed.png`（Win 侧 `...\install-uninstall-validation-20261229\`），可见候选首项「1. 你好」与提交后的「你好」；测试后 `RimeUserDir` 恢复、临时任务注销、`WeaselServer` 回 session 1 |
| Windows 安装/卸载脚本最终静态检查 | PowerShell Parser | 通过 | `install-windows.ps1`、`uninstall-windows.ps1`、`package-windows-weasel.ps1`、`sign-windows-uninstaller.ps1` 解析错误 0；`uninstall-windows.ps1 -DryRun` 与 `install-windows.ps1 -Installer ... -DryRun` 退出 0（SHA-256 与签名者校验通过）；本地与 Windows 远端文件哈希一致 |
| Windows 重启/安全交互边界 | — | 未验证 | `PendingFileRenameOperations` 中 Weasel 相关项从 14 增至 20（含 `System32\weasel.dll.old.*`、`~nsu2.tmp`）；未重启，故重启后 TSF 持久化与待重命名清理未验证；带 MOTW 的 SmartScreen 交互点击、托盘/任务栏可见图标（用户配置 `display_tray_icon=false`）、独立 RimeFlow CLSID 共存、WinSparkle 应用内升级/公网下载安装均未验证 |
| macOS 新包构建与静态/签名校验 | 本地固定证书打包 + `pkgutil --expand-full` + `verify-macos-app.sh` + `codesign` | 通过 | `clients/macos/package/RimeFlow-1.1.2.pkg` 54,726,410 bytes，SHA-256 `4b883e1fb91917621f6f7940b52a9d4551af8595911590423999f991150b7b0f`；app CDHash `c123f74b7341a301fc726d84197f87503fdc079a`，`flags=0x0(none)`、`Authority=RimeFlow Stable Signing`、leaf DR `f22e2c9b…`；`PackageInfo` 已无 `postinstall-action="logout"`；包内 `postinstall` baked `app_name="RimeFlow"`；严格 codesign 通过 |
| macOS 安装/卸载脚本 dry-run | `install-macos.sh --pkg ... --dry-run`、`uninstall-macos.sh --dry-run` | 通过 | 安装侧 SHA-256 校验通过；卸载侧输出将禁用输入源、停止 RimeFlow、移到 Trash、忘记新旧包 ID，并声明保留 `~/Library/RimeFlow`；`bash -n` 通过 |
| macOS 1.2.0 分架构包与更新发布门禁（2026-12-30） | 固定签名 `make archive`；`verify-macos-app.sh`；`verify-sparkle-appcast.mjs`；`install-macos.sh --dry-run`；篡改包负例 | 通过 | 生成 `RimeFlow-1.2.0-arm64.pkg`（68,826,637 bytes，SHA-256 `fb4527fd7ebbbaf7d02c77cdc1f9f4a080287961258c5ff502b13be1b758c175`）和 `RimeFlow-1.2.0-x86_64.pkg`（69,141,884 bytes，SHA-256 `5ea15687182ac289afff65a3a45046b1fed44fd3c33859ca599dc7362776f1fd`）；两架构 Info.plist 元数据/`SUFeedURL`/横向 7 候选/固定皮肤、严格签名、逐 Mach-O 单架构、Appcast 公钥验签与 SHA-256 全部通过；篡改包触发 `Sparkle Ed25519 signature verification failed`；`verify-theme-store.sh`、`verify-theme-rime.sh` 与 `verify-version-policy.sh` 均通过。未执行管理员安装、稳定 Release 发布与公网 Sparkle 升级 |
| macOS 真实卸载→重装→输入回归 | `sudo sh scripts/uninstall-macos.sh --yes` 等 | 本轮未执行（等待管理员授权） | 已在内建屏终端打开授权流程，但用户临时离开；按要求关闭待授权终端并取消后台监视。取消后应用/回执/TIS/进程/官方 Squirrel manifest `6de9eae1…`/用户稳定数据 manifest `18509a62…` 全部保持基线、`.Trash` 无新增项。下一步：回到 Mac 后在 Terminal 授权执行卸载→核对→用 `install-macos.sh --pkg` 重装→内建屏 TextEdit 验证 RimeFlow 与 Squirrel 均 `nihao`→「你好」 |
| macOS 其余边界 | — | 未验证 | Gatekeeper 图形提示（本地包无 quarantine）、升级后 TCC/Keychain 继承、Sparkle 应用内跨版本升级与公网下载安装、x86_64 运行态 |

## 雾凇拼音集成与 Android 九键验证记录（2026-12-29）

- 合规：`node scripts/check-licenses.mjs --resource-dir build/resources/rime-ice` 通过；
  `licenses/rime-ice/LICENSE` 与固定 `full.zip` 内 `LICENSE` 哈希一致；prepare 两次输出
  manifest 完全一致。
- macOS：`make release` 成功生成 `RimeFlow.app`，`Contents/SharedSupport/default.yaml`
  只暴露 `rime_ice` 与 `rimeflow_t9`；用产物内 `rime_deployer` 在 `--mode none` 下成功
  编译两套 schema。
- Android：OpenJDK 17 + Gradle 9.8.1 构建 arm64-v8a Debug APK（含雾凇资源）；Android 15
  （API 35）模拟器 `melohub_api35` 完成首次向导、Rime 部署（4 个 schema 成功，0 失败）、
  方案列表自动写入 `rime_ice` + `rimeflow_t9`、九键实际输入（`64 → 你`、`64426 → 你好`）、
  1 键中文标点候选、底行「，」/长按「。」、中英切换、字母通到全键盘后长按方案返回
  九键、候选上屏与退格。
- 九键预编辑拼音化：单测 `NineKeyPreeditTest`（Kotest）覆盖数字→拼音、光标符
  `‸`（U+2038）偏移映射、手动分词 `'`、光标落在音节内、音节数不匹配/非纯拼音/其他方案
  回退；模拟器实测 `64` 预编辑 `ni`、`64426` 预编辑 `ni hao`、退格后 `ni ha`、候选上屏
  「你好」、1 键空闲标点菜单、底行标点键正常。
- 修复：Trime `TrimeInputMethodService` 在 `ThemeScope` 未就绪时延后输入视图创建、但
  主题就绪后不重建输入视图的冷启动空白键盘竞态；重装/冷启动场景下已验证键盘自动出现。
- 未验证：Android 真机与 armeabi-v7a/x86 等其他 ABI；Windows 实机构建与安装。上述
  Phase 1/2 记录中“Trime 九宫格/全键盘实际输入”一项已被本记录取代（仅模拟器范围）。

## Android 键盘主题与交互复验（2026-12-29）

针对“微信输入法 / 豆包式九宫格并支持中英文切换、26 键独立样式”的视觉与交互调整：

- 实现：新增 `clients/android/app/src/main/assets/shared/trime.custom.yaml`，通过
  `patch:` 叠加 `default`（RimeFlow Light）/`rimeflow_dark` 两套配色与
  `rimeflow_t9`、`qwerty`/`default`、`number`、`symbols` 键盘；未修改上游
  `trime.yaml`。`AppPrefs` 的 `hide_key_symbol` 默认改为 `true`；新增
  `label_transform: always_uppercase`（英文状态 26 键仍显示大写字母）；
  `ButtonsBarUi` 右侧按钮组改为居中；工具栏在原有按钮基础上增加设置入口并放大圆形按钮。
- 交互：`KeyboardWindow.toggleRimeFlowLayout()` 通过切换 `rimeflow_t9` / `rime_ice`
  schema 完成九键与 26 键切换；`onRimeOptionUpdated` 监听 `ascii_mode`，中文九键按
  `中/英` 自动切到 26 键英文键盘，切回中文时恢复之前的九键。`CommonKeyboardActionListener`
  新增 `rimeflow_toggle_layout` 命令分发。
- 冷启动：`Rime.syncInitialStatus()` 在引擎启动/维护后用短暂轮询同步初始 schema 与
  status；重装 APK 后首次弹出键盘即显示 `rimeflow_t9`，不再先显示 26 键等待首次按键
  才切换。
- 模拟器实测（Android 15 / API 35，`melohub_api35`，arm64-v8a Debug APK）：
  - 浅色九键：`，` `。` `？` 左列、`@#` 与 2–9 的 3×3、右列退格/回车/表情、底行
    `符号` `123` `空格` `中/英` 回车；按 `64426` 候选栏出现预编辑 `ni hao` 与首选
    「你好」，点选候选上屏（系统设置搜索框显示「你好」）；
  - 中英切换：九键按 `中/英` → 26 键大写字母键盘（工具栏显示 `En`）→ 输入 `hi`
    上屏；按 `英` 回到中文九键；
  - 布局切换：工具栏键盘按钮 → schema `rime_ice` + 26 键（中文），输入 `nihao` 候选
    显示 `ni hao` /「你好」并上屏；再点一次 → schema `rimeflow_t9` + 九键；
  - 深色模式：`cmd uimode night yes` 下九键/26 键/数字/符号页使用 `rimeflow_dark`
    （深灰背景、白色/浅灰文字、绿色强调键）；`cmd uimode night no` 自动恢复浅色；
  - 数字页（0–9、退格、返回、符号、`，`、`.`、回车）与符号页（30 个标点，点击直接
    上屏）可用；九键 `@#` 与 `符号` 均可打开符号页，`返回` 回到当前 schema 的默认键盘；
    工具栏设置（齿轮）按钮可打开 Trime 主设置页；
  - 日志仅见既有 `ThemeDiagnostics: unknown key 'android_keys'`（上游忽略项），无
    `ThemeLoader`/`UnsupportedDsl`/未知颜色错误；`spotlessCheck`、
    `NineKeyPreeditTest`、`sh scripts/check-trime-assets.sh` 通过。
- 未验证：参考截图中的语音输入、AI 等按钮未实现；剪贴板、表情工具栏按钮、长按工具
  行为、真机、其他 ABI/Android 版本、横屏布局、深色下候选词长文本滚动仍待真机回归。
  首轮验证中曾出现一次模拟器进程退出，重启 AVD 后复验通过。

## 2026-12-30 收尾复核

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| macOS 皮肤存储 | `bash clients/macos/scripts/verify-theme-store.sh` | 通过（30 项断言） |
| macOS 皮肤 librime 会话 | `bash clients/macos/scripts/verify-theme-rime.sh` | 通过（含用户主题 `__include`、`page_size=9` 与损坏配置回退） |
| macOS 版本策略 | `bash clients/macos/scripts/verify-version-policy.sh` | 通过 |
| Rust 公共包 | `cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --workspace` | 通过（协议 1 项 + sync-core 35 项，server_e2e 需服务端未跑） |
| 服务端 | `pnpm --dir server typecheck`、`pnpm --dir server test`、`pnpm --dir server build` | 通过（15 项测试） |
| Android 同步存储 | `./gradlew :app:testDebugUnitTest --tests 'com.osfans.trime.rimeflow.RimeFlowStoreTest'` | 通过 |
| Android 格式 | `./gradlew spotlessCheck` | 通过 |
| Windows 同步接线静态检查 | `x86_64-w64-mingw32-g++ -std=c++17 -fsyntax-only -Wall -Wextra -Werror`（`RimeFlowSyncService.cpp`、`RimeFlowSyncDialogs.cpp`、`AppRulesDialog.cpp`，使用 stub `stdafx.h`）、`xmllint --noout` 校验 `WeaselServer.vcxproj`/`.filters` 与 `Directory.Build.props`、`git -c core.whitespace=cr-at-eol diff --check` | 通过（仅静态检查，不等价于 MSVC 编译） |
| Windows 同步接线构建与实机联测 | — | **未验证**：Windows 主机离线，`build-windows-sync-core.ps1`、MSVC/NSIS 构建、持久化发件箱重启补发、配对/设备/历史对话框与实机剪贴板同步待实机执行 |

2026-12-30 子模块本地提交（尚未 push）：`clients/windows` 为 `bd3f399`（同步服务接线）、
`67cd9c9`（按应用输入规则）与 `e59b729`（持久化发件箱与同步对话框），`clients/macos` 为
`803c25b`，`clients/android` 为 `036c26b`；主仓库 `.github/upstream-pins.json` 与 gitlink
由 `node scripts/verify-pins.mjs` 校验。
