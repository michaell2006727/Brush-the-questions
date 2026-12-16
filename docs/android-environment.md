# Android 开发环境

## 排期 05 导入任务本地验证

2026-12-08 默认直接导入界面：iQOO 12 安装 SHA-256 `710F338A2E0DD1E5CD9BC2C9DA029156CF6904C074408925108811ED4E46E4A8` 调试包，真机检查 AI 圆点选中与取消、默认直接点击文件打开 Android 系统选择器。前端类型检查、构建及 APK 签名校验通过；本轮未重新验证上传请求及记录删除，先前版本测试见下。实际解析和 AI 调用未实现。

2026-12-05 紧凑卡片预览：iQOO 12 安装 SHA-256 `F93E0042B8C44B0AB78512A51CD868E00ACB2E500F67101A22476BE3255A6830` 的调试包，真机检查两张并排卡片、圆形图标及文字完整性；两段说明在该设备上各换为两行。未选择方式点击文件显示引导，选择 AI 后显示选中态且引导消失。前端类型检查、构建及 APK 签名校验通过。本轮未重新测试上传删除，相关先前版本测试见下。

2026-12-05 界面细调复测：iQOO 12 安装 SHA-256 `692EFD6870C6A56293405BA0F898BBCB10924140408A88D9D6E32637C30C12DE` 调试包，核对卡片缩小、标题和说明对齐、返回箭头、AI 选中态及未选方式时的引导。前端类型检查和构建、APK 签名校验通过；该轮未重新执行完整上传及删除回归，先前真机测试见下。

2026-12-05 补充导入页及删除记录：iQOO 12（V2307A）安装 SHA-256 `692EA0E1D6E382DC69768AB22B1A2BD991D94EDA4CE11EA0DEAEA12076571C6E` 的调试包，连接仅本机测试服务。未选方式点击文件显示引导且未打开系统选择器；直接和 Agent 选中态、系统文件选择器、加密 PDF 提示、上传、取消与重试、删除确认及重开恢复均已实测。直接模式的测试记录删除后从列表消失，数据库中原文件字节与上传前 SHA-256 一致；Agent 模式记录重启后仍显示。成功上传使用的是合成 DOCX 结构样本，仅验证上传状态和页面，不能作为真实文档解析验收。两账号越权、未登录、重复删除、隐藏后重试和原件保留另由服务端测试覆盖。Agent 调用及生成题库未实现，未执行外部 AI 调用。

2026-12-04，Issue #6。iQOO 12（V2307A，Android 16）安装本分支调试包并连接本地测试服务。系统选择器选择文件、损坏 PDF 提示、上传有效测试 PDF、离开后恢复任务、取消及重试同一任务均通过。加密 PDF 在手机显示解密提示；停止本地服务后显示重试，服务恢复后重试只保存一条 Agent 模式任务。测试 PDF 为合成文件，未用于原题提取验收。

15 项服务端测试、Clippy 和前端构建通过。测试覆盖重复上传、账号隔离、越权取消、损坏文件、加密文件及重试。应用当前只将服务器已保存的任务显示为“已上传，待解析”。具体格式解析、部分解析失败范围、生成题库、用户真实资料的题目还原和 Agent 调度由后续对应 Issue 实现和验收。

真机 APK 为 `build/releases/brush-questions-auth-0.3.0-arm64-debug.apk`，SHA-256 `C4AB4A367EBCC82D5D56FECE694C7DAAC438DB80617147B209C3B9E310E84361`。测试脚本和证据位于已忽略的 `build/auth/iqoo05-ui/`、`build/auth/iqoo05-encrypted/`、`build/auth/iqoo05-network/`。本项尚未合并。

验证日期：2026-11-20。工作目录：`E:\shuati`。

当前工具检查、符号链接、ARM64 原生编译、最小 Tauri APK 打包及签名验证均通过。最小工程与账号功能的当前状态分别见末尾排期 01 / 02；完整刷题业务、服务部署及 iQOO 业务验收尚未完成。当前阶段不使用 Docker。

## 日常使用

在项目根目录打开 PowerShell：

```powershell
. ./scripts/enter-env.ps1
./scripts/check-env.ps1
./scripts/smoke-env.ps1
./scripts/smoke-tauri.ps1
```

| 命令 | 用途 |
|---|---|
| `. ./scripts/enter-env.ps1` | 激活当前终端的工具路径与缓存目录；新终端需重新执行，开头的点和空格不能省略 |
| `check-env.ps1` | 检查工具、SDK、Rust Android 目标、MSVC 及真实符号链接权限 |
| `smoke-env.ps1` | 离线编译并链接微型 ARM64 Android 共享库，核对 ELF 架构 |
| `smoke-tauri.ps1` | 构建不含业务的最小 Tauri APK 并验证签名，首次需要联网下载依赖 |

脚本只设置当前 PowerShell 进程环境，不修改系统或用户 PATH。版本配置见 [android-toolchain.json](../config/android-toolchain.json)，Rust 版本另由 [rust-toolchain.toml](../rust-toolchain.toml) 固定。

## 已验证版本与位置

| 工具 | 版本 | 本机位置 |
|---|---|---|
| Node | 24.15.0 | 复用本机安装 |
| 完整 JDK | 21.0.6 | `D:\应用`，包含 javac |
| pnpm | 10.34.9 | `build/tools/node-tools` |
| Tauri CLI | 2.11.4 | `build/tools/node-tools` |
| Rust / Cargo | 1.99.1，含 rustfmt / clippy | `build/tools/rustup`、`build/tools/cargo` |
| Rust Android target | `aarch64-linux-android` | 由本项目 rustup 管理 |
| Android Command-line Tools | 23.0 | `build/tools/android-sdk/cmdline-tools/latest` |
| Android SDK / Build Tools | API 36；36.0.0 和 35.0.0 | `build/tools/android-sdk` |
| Android NDK | 27.0.12077973，clang 18.0.1 | `build/tools/android-sdk/ndk/27.0.12077973` |
| Gradle | 8.14.3 | `build/cache/gradle`，由工程 wrapper 管理 |
| Android Gradle Plugin | 8.11.0 | 由生成的 Android 工程管理 |
| ADB / Platform Tools | 37.0.1 | `build/tools/android-sdk/platform-tools` |
| Windows C++ / MSVC | Build Tools 2022 17.14.45 / MSVC 14.44 | `build/tools/msvc`，含 Windows 11 SDK |

MSVC 安装完整且可启动，验证时无需重启。Tauri 生成工程使用 compileSdk/targetSdk 36、minSdk 24；这是测试工程配置，实际手机兼容性仍需真机确认。

Gradle、Android 用户数据和 npm 缓存分别位于 `build/cache/gradle`、`build/cache/android`、`build/cache/npm`。下载件和日志位于 `build/downloads`、`build/logs`。微软安装器仍可能使用 Windows 临时目录和共享组件目录。

## 本机配置与换电脑准备

本机配置为已忽略的 `build/environment.json`。新机器按上表和官方来源安装或定位工具，建立对应的 `build/tools` 目录，再创建配置：

```powershell
New-Item -ItemType Directory -Path build -Force
if (-not (Test-Path -LiteralPath build/environment.json)) {
    Copy-Item -LiteralPath config/environment.example.json -Destination build/environment.json
}
```

修改 `javaHome` 为真实完整 JDK 路径；已有配置不要覆盖。克隆 GitHub 仓库只获得脚本、版本清单、配置示例和锁文件，不会自动安装外部工具。

Windows 开发者模式须开启，使普通终端可以创建 Tauri 打包所需的 `.so` 符号链接。在 Windows 设置中开启“开发者模式”后，运行 `check-env.ps1` 验证。需要用脚本配置时，自行在管理员 PowerShell 运行：

```powershell
& E:/shuati/scripts/enable-windows-devmode.ps1
```

该脚本先在 `build/windows-devmode-before.json` 备份原值，仅调整开发者模式 DWORD，不启用设备门户或设备发现，不自动提权或重启。本机目前已开启，无需重复设置。

## 构建约束

- 保留 `scripts/fixtures/tauri-smoke.Cargo.lock`，沿用上游兼容组合：Tauri 2.11.5、runtime 2.11.3、runtime-wry 2.11.4、tauri-build 2.6.3，避免无理由全量升级依赖。
- 通过工程 `package.json` 的 `pnpm tauri` 入口初始化和构建，确保生成正确的 Gradle 回调；`smoke-tauri.ps1` 已执行此流程。
- AGP 8.11.0 默认需要 Build Tools 35.0.0，因此与 36.0.0 一并保留。具体兼容关系见 [AGP 官方说明](https://developer.android.com/build/releases/agp-8-11-0-release-notes)。
- 生成的最小工程在 `build/tauri-environment-check`，离线原生检查工程在 `build/environment-smoke`；它们均为环境验证用途。

## 当前验证结果

已通过工具检查、真实符号链接创建/读取、ARM64 共享库编译链接、最小 Tauri APK 打包以及 APK v2 签名验证。`aapt2 dump badging` 已核对包名、版本、target SDK 和实际原生 ABI。

| 测试 APK 项目 | 结果 |
|---|---|
| 路径 | `build/tauri-environment-check/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk` |
| 包名 / 版本 | `com.brushquestions.environmentcheck` / `0.0.1`，versionCode 1 |
| 实际原生 ABI | 仅 `arm64-v8a`；universal 文件名不代表包含全部 CPU 架构 |
| target SDK / compile SDK | 36 / 36 |
| 大小 | 131,988,265 字节，调试包 |
| SHA-256 | `E9FD51CBDDFF68A7A7052DC5E52B0239F4F16C8C8EB7CD97782341193539EC56` |
| 签名 | Android 调试签名，APK Signature Scheme v2 验证通过 |

测试包只显示环境检查页面，不包含题库、登录、AI 或刷题功能，也未安装到手机。重建可能改变哈希，届时以实际文件和验证输出为准。

## 定版界面体验 APK

体验版源码位于 `apps/android-preview/`。构建脚本将定版界面资源打包进 Android 应用，生成目录和安装包都在本地 `build/`。

```powershell
./scripts/build-android-preview.ps1
```

输出 `build/releases/brush-questions-ui-preview.apk`。手机端显示「个人刷题 · 体验版」，包名为 `com.brushquestions.uipreview`，使用独立的 ARM64 调试签名包。本包的本机 Excel 导入与练习用于体验测试，正式账号、服务端同步和 AI 服务仍待接入。

0.1.1（版本号 1001）沿用 0.1.0 的包名与签名，可用下面的命令覆盖安装。浏览器触屏验证通过，iQOO 重点复测练习方式图标、答题卡和选项卡片的点按反馈。

## iQOO 真机连接

真机调试时，用支持数据传输的 USB 线连接 iQOO，开启开发者选项和 USB 调试，在手机上确认授权，再执行：

```powershell
. ./scripts/enter-env.ps1
adb devices
./scripts/check-env.ps1 -RequireDevice
adb install -r .\build\releases\brush-questions-ui-preview.apk
```

设备须显示为 `device`；`unauthorized` 表示手机尚未授权。连接后记录型号、Android / OriginOS / WebView 版本和 CPU 架构。打开体验版，先检查底部导航和长题排版，再从手机「下载」目录导入 Excel，重开应用后确认题库仍可打开。iQOO（V2307A）已从 0.1.0 覆盖安装到 0.1.1（版本号 1001），确认首次安装时间保留且应用处于前台。三处 UI 修复的真机复测待完成。

## 保存范围与官方来源

GitHub 保存当前文档、脚本、版本配置、配置示例和依赖锁文件。工具安装目录、缓存、下载件、日志、测试 APK、密钥和私人资料不提交；旧草稿及一次性调研仅保留在本地已忽略目录。

- [Tauri 开发前置条件](https://v2.tauri.app/start/prerequisites/)
- [Android SDK 官方工具](https://developer.android.com/studio)
- [Google SDK 官方包清单](https://dl.google.com/android/repository/repository2-1.xml)
- [Rust 官方安装](https://rust-lang.org/tools/install/)
- [Microsoft Build Tools 安装说明](https://learn.microsoft.com/en-us/visualstudio/install/use-command-line-parameters-to-install-visual-studio)
- [Windows 开发者模式](https://learn.microsoft.com/en-us/windows/advanced-settings/developer-mode)

Command-line Tools ZIP 已按 Google 清单 SHA-1 `57d04f2d75eb8e8fffc5000a987e5de4b5a63e9d` 校验；rustup-init 和 Gradle ZIP 已按官方 SHA-256 校验，Gradle 摘要保存在版本配置中。SDK/NDK 使用 Google 官方 CLI 安装。

## 排期 01：最小工程

2026-11-29，关联 GitHub Issue #2（PRD MOB-01 / AC-29）。本轮只接入工程和上游题型枚举，未接通注册登录、私人题库、服务器同步或真实 AI 服务。

### 来源、归属与边界

Exameow 固定提交为 `17246a51fa81463b51bdedb62371f6a7e7c477d0`。`config/upstream-baseline.json` 记录复用文件、原文件 SHA-256、目标文件、修改说明、全部原服务端路由与 Tauri 命令的停用清单。原 `LICENSE` 和 `THIRD_PARTY_LICENSES.csv` 原样保留；此基线没有 NOTICE，本项目新增 NOTICE 说明归属。声明随 APK 的界面资源一起打包，并提供“开源声明”入口。

| 位置 | 归属与本轮差异 |
|---|---|
| `packages/shared/src/types.ts`、`packages/model/src/lib.rs` | 选取上游 QuestionType / Difficulty；保留五种题型、序列化名称与中文标签，移除编题参数及宽松猜测型反序列化 |
| `apps/android/vite.config.ts`、Tauri 启动、Axum 路由 | 改造上游最小启动结构；前端仅保留 Vue 构建，客户端不注册上游命令或插件，后端仅允许健康检查 |
| `apps/android/src/`、构建脚本、服务健康响应 | 本项目最小框架实现；未复制上游业务 UI、供应商设置或本地业务存储分流 |
| `apps/android-preview/` | 本项目此前定版的界面与本地示例，构建时复用，保持单一源码；在入口和体验页标明示例/本机数据 |

服务端只挂载 `GET /api/v1/health`，返回状态、版本与 API 版本。不提供静态目录、文件下载、私人 API、AI、搜索、聊天、MCP、公开考试或通配 CORS。默认监听回环地址，环境变量 `BRUSH_LISTEN` 可由开发者更改；当前没有部署和 HTTPS 服务。原解析器只完成入口审计，未编译或接入，后续导入 Issue 再按格式复用。

### 可重现命令

准备本文件前述工具和 `build/environment.json` 后，在项目根目录运行：

```powershell
. ./scripts/enter-env.ps1
pnpm.cmd install --frozen-lockfile
pnpm.cmd build
cargo fmt --all --check
cargo test --locked
cargo clippy --locked -- -D warnings
cargo run --locked -p brush-server
```

服务启动后，另开终端验证 `Invoke-RestMethod http://127.0.0.1:3000/api/v1/health`。前端开发使用 `pnpm.cmd dev`；当前客户端不连接业务 API。普通用户没有服务器地址或供应商配置入口。

Android 构建运行 `./scripts/build-android.ps1`。脚本先按锁文件安装依赖并完成前端类型检查/构建，再把源文件转换为 `build/android-framework/` 内的打包暂存工程，所有 Android 生成工程和 APK 均在 `build/`。暂存工程只用于打包，不是另一个开发目录；不要在其中开发。Rust 目标输出在 `build/cargo-target/`，界面产物在 `build/client-dist/`。新的依赖由根目录 `pnpm-lock.yaml` / `Cargo.lock` 固定。当前 GitHub OAuth 授权没有 workflow 权限，新增 CI 配置被拒绝，因此本次不上传工作流，也不声称 GitHub CI 通过；使用本地已提交源码的干净归档在 `build/` 内完成验证。

### 本轮验证与交付

| 检查 | 2026-11-29 本地结果 |
|---|---|
| 锁文件安装、Vue 类型检查、Vite 生产构建 | 通过 |
| `cargo fmt --all --check`、`cargo clippy --locked -- -D warnings` | 通过 |
| `cargo test --locked` | 5 项通过：共享题型、非法题型拒绝、健康响应、越界路由、健康接口拒绝写入 |
| 实际启动 Axum 进程并发送 HTTP | 健康响应通过，112 次旧入口/未实现私有入口请求均为 404 |
| Chrome 触屏、393×852 / 320×640、正式包 CSP | Vue 启动、四底栏、窄屏、声明页、定版题库→练习方式→返回通过；无页面错误、无外部请求 |
| ARM64 Android 原生编译、Gradle APK 打包 | 通过 |
| 已提交源码的干净归档重建 | `684bf91` 归档在 `build/framework-clean-684bf91/` 中验证，冻结安装、Vue 构建、5 项 Rust 测试、格式、Clippy、ARM64 APK 构建与签名全部通过；仅复用已安装工具和下载缓存，未复用 node_modules 或编译产物，无嵌套 Git 仓库、无开发修改 |
| APK 签名与元数据 | v2 调试签名通过，包名/版本/ABI 与下表一致 |
| iQOO 安装、启动和系统返回 | 待用户复核；本轮 `adb devices -l` 没有已连接设备，未安装 |
| 真实业务、跨设备与正式签名发布 | 未实现/未执行，属于后续对应 Issue |

| 框架预览 APK | 值 |
|---|---|
| 文件 | `build/releases/brush-questions-framework-0.2.0-arm64-debug.apk` |
| 包名 | `com.brushquestions.app`（独立于既有 `com.brushquestions.uipreview`，不会覆盖该体验包） |
| 版本 | 0.2.0 / versionCode 2000 |
| ABI / target SDK | 仅 arm64-v8a / 36 |
| 签名与用途 | Android 调试签名，仅用于框架复核；后续正式签名需单独确立 |
| 大小 | 267,378,433 字节（含调试原生库及定版体验资源） |
| SHA-256 | `C47BA8ABC8B933F656960207E811BD59157DEB45733871C62BC7CE8267828274` |

本地构建日志为 `build/logs/android-framework-build.log`，浏览器/HTTP 验证证据和截图位于 `build/framework-browser/`，均不上传 Git。干净归档的 Android 日志为 `build/framework-clean-684bf91/build/logs/android-framework-build.log`。归档仅用于构建验证，后续开发继续在项目根目录进行。重建可能改变 APK 哈希，以实际文件为准。

复核步骤：在 iQOO 安装此框架预览 APK，打开“个人刷题 · 框架预览”，确认空题库与开发预览提示；点击四个底栏，再打开“查看定版界面体验”，选择示例题库并确认练习方式页可打开，通过顶部“返回”回到框架页；最后检查“开源声明”。本轮不验证登录或题库同步。若使用 USB 安装：

```powershell
adb install -r .\build\releases\brush-questions-framework-0.2.0-arm64-debug.apk
```

排期 01 经用户复核并实际合并 GitHub main 后，才从最新 main 创建排期 02 的“功能-注册登录与会话”分支。

## 排期 02：按需登录与会话

2026-12-02 注册与登录新版复测。iQOO 12（Android 16）已覆盖安装同一 0.3.0 调试应用。真机通过游客首页、按需登录与取消、无开源声明入口、登录和注册字段切换及系统键盘显示，聚焦时只留一条细边线。用两个新账号分别验证 3 位账号加 8 位密码、16 位账号加 24 位密码，均成功注册、自动登录并回到导入入口。“我的”分别显示对应账号。四个超出长度边界的输入均正确提示并保留值，重复账号、确认密码不一致和错误密码均被拒绝。已验证后台切回、强停重开后的会话恢复、退出后强停重开仍为游客。用旧版服务创建的长账号和长密码在新版真机成功登录。

13 项服务端测试和 14 组浏览器回归通过。打包资源保留 LICENSE、NOTICE 和第三方清单，02 不生成开源声明网页。最新复测 APK 的 SHA-256 为 `4681BFE11E8D988F4AF1F1CB7D95BF55A3D8CDCA543EDC08A2D6268A9B527ADB`。真机证据保存在 `build/auth/iqoo12-retest/`，含通过记录及注册字段聚焦截图。密码安全键盘开启时，ADB 整屏截图受系统保护，焦点样式另用真机 WebView 截图和实际计算样式核对。

2026-11-30，关联 Issue #3 / SEC-01 / AC-26。用户授权在 01 尚未复核时，以独立依赖分支先开发 02。本节优先于排期 01 记录中的旧启动顺序；这不是 01 已验收的声明。

### 分支和交付隔离

01 的分支 `基础-上游框架接入` 固定在 `997a1f02261b2deac13489fbcae4028c70ed9045`，PR #40 仍待用户复核；本次不修改、合并或删除它。02 位于 `功能-注册登录与会话`，PR 以 01 分支为基线，仅展示 02 差异，并保持草稿以防提前合入 01。01 验收合并 main 后，再调整 02 的 PR 基线。

01 APK 文件和 SHA-256 已复核未变化：`C47BA8ABC8B933F656960207E811BD59157DEB45733871C62BC7CE8267828274`。02 使用独立包名、日志和暂存目录。旧定版体验源码未修改；02 包不包含该本地示例入口，避免示例账号、示例密码和本地题库被误认为真实账号业务。

### 已实现行为

- 首次进入游客首页。点击导入、练习、错题或个人入口才进入登录；可切换注册、取消返回。注册后自动登录，并恢复原目标页。登录不会自动上传或执行尚未实现的导入功能。
- 账号 API：`POST /api/v1/auth/register`、`POST /api/v1/auth/login`、`GET /api/v1/auth/me`、`POST /api/v1/auth/logout`。除健康检查外，其他已有上游及未来题库/文件业务路由仍未挂载。完整资源账号隔离是后续 Issue #4，不在这里声称已完成。
- 无默认账号或密码。账号为 3–32 位文字、数字及 _ . -，查找/重名比较忽略大小写及首尾空格；密码为 8–128 位，不裁剪密码。注册必须确认密码。密码使用 Argon2id 随机盐哈希，256 位随机会话令牌仅保存 SHA-256 摘要；固定 7 天到期，服务器判定时间，退出仅撤销当前设备会话并支持重试。
- 注册/登录按实际连接 IP（20 次/分钟）及账号（8 次/分钟）限流；哈希工作并发上限 4，JSON 请求体上限 4096 字节。无通配 CORS、无 Cookie 登录，不信任客户端账号 ID 或转发 IP 头。当前用于本地开发，反向代理、HTTPS 与注册上线策略需部署阶段单独验证。
- Android 通过项目自己的 Tauri 命令调用后端，令牌不返回 Vue 界面。使用 Android Keystore AES-256-GCM 加密记录，私有首选项仅存密文；写入会立即读回核对，退出检查清除成功。备份、设备传输排除该文件，打包时显式禁止 Android 备份，并用 aapt2 检查最终 APK 属性。不提供明文存储回退。密码不持久化。
- 平台不支持安全存储时返回失败；系统读写失败、断网或撤销失败不显示成功。旧的登录校验响应不能覆盖后来的退出。页面恢复、退出后清空、不同账号身份分别验证。浏览器仅为开发测试入口，令牌仅在当前页面内存，刷新后需登录；未放入 localStorage/sessionStorage/IndexedDB/Cookie。
- 开源声明在应用内展示，打开/返回不销毁当前登录页面上下文；Android 系统返回处理已接入，实际设备行为仍待验证。

### 数据迁移和恢复边界

运行时默认在已忽略的 `data/auth.sqlite` 保存账号与会话；开发测试可设置 `BRUSH_DATA_DIR` 指向 `build/` 下独立目录。`packages/server/migrations/001_accounts.sql` 为事务迁移，记录 schema_migrations 与 user_version=1。新库才初始化；未知版本或非空的未版本化文件直接拒绝，不重建、不删除原数据。账号和会话经服务重启可读取。

这是账号存储，不代表 Issue #5 的题库/附件持久化已经实现。运维恢复方案：停服务后先完整保留 auth.sqlite 及仍存在的 WAL/SHM 文件，另存受保护副本；不从运行中只拷贝主文件，不删除文件来修复迁移错误；恢复和回滚先在独立测试位置核对版本及账号数据。01 不读取该认证库，回退代码时保留认证库。该恢复/回滚方案尚未做完整恢复演练；普通题库备份不得直接打包密码哈希或会话表，正式备份恢复由后续 Issue 实现。

### 本地运行与安装

API 地址由开发者编译配置，用户界面不填写地址。生产构建只接受 HTTPS；调试构建仅额外允许 loopback HTTP，不接受任意 HTTP、带账号密码、查询或路径的地址。默认账号预览 APK 固定使用 `http://127.0.0.1:18331`，是本地测试地址，不是已部署的服务器。

在项目根目录的一个 PowerShell 终端运行：

```powershell
. ./scripts/enter-env.ps1
$env:BRUSH_LISTEN = '127.0.0.1:18331'
$env:BRUSH_DATA_DIR = Join-Path (Get-Location) 'build/auth/manual-data'
cargo run --locked -p brush-server
```

另一个终端构建/连接设备：

```powershell
. ./scripts/enter-env.ps1
./scripts/build-android.ps1
adb reverse tcp:18331 tcp:18331
adb install -r .\build\releases\brush-questions-auth-0.3.0-arm64-debug.apk
```

只有连接的设备和正在运行的本地服务可通过上述方式测试真实注册。没有服务时首页和登录表单仍可打开，提交显示连接失败。未部署公网服务，不配置真实 AI 供应商。此包用于独立开发复核，不能代替正式产品的签名/地址配置。

### 验证结果与待验证

| 项目 | 2026-11-30 结果 |
|---|---|
| 冻结依赖安装、Vue 类型检查、Vite 构建 | 通过 |
| Rust 格式与 Clippy（默认 model/server 成员、含测试目标、拒绝警告） | 通过 |
| Rust 测试 | 14 项通过（原 5 项 + 9 项账号边界），覆盖重复/并发注册、格式与大小、哈希存储、不同账号身份、设备会话独立退出、到期、限流、数据库重启及拒绝未知迁移 |
| 实际 Axum 后端 + Chrome 触屏 | 14 组交互通过：首页不请求登录、按需登录/取消、确认密码、注册登录回到导入、空库、无普通存储凭据、退出撤销、错密码、失效重登恢复页面、退出失败不误成功、迟到请求不恢复已退出会话、320px 表单、迟到导航不覆盖首页；另验证开源声明返回保持登录 |
| Android ARM64 编译/打包/调试签名 | 通过；已检查最终 APK 的备份禁止属性及规则资源 |
| 原生网络注册/登录、Android Keystore 真机加密读回、退出清除、进程重启恢复、后台恢复、系统返回和键盘 | 待验证：本轮 adb 未发现设备，编译与浏览器结果不能代替这些项目 |
| 公网 HTTPS、真实部署、多资源隔离、题库业务与正式签名升级 | 未执行/未实现，按后续对应事项验证 |

本地日志位于 `build/auth/server-tests.log`、`build/auth/clippy.log`、`build/logs/android-auth-build.log`；浏览器截图、结果及一次性测试脚本位于 `build/auth/` 和 `build/framework-browser/auth-test.mjs`。测试只使用临时账号与独立数据库，未接触私人题库和原文件。GitHub CI 未配置，不声称检查已在 GitHub Actions 通过。

| 02 账号预览 APK | 值 |
|---|---|
| 文件 | `build/releases/brush-questions-auth-0.3.0-arm64-debug.apk` |
| 包名 / 版本 | `com.brushquestions.authpreview` / 0.3.0，versionCode 3000 |
| 架构 / target SDK | 仅 arm64-v8a / 36 |
| 大小 | 171,683,493 字节，开发调试包 |
| SHA-256 | `B2E77EE90B6D9D968008CDBE5FC03666054DCC5AA9053354BC287E2FB19C90AD` |
| 备份属性 | 已从最终 APK 检查 allowBackup=false、fullBackupContent 和 dataExtractionRules 引用 |

登录、注册和游客首页截图分别在 `build/auth/login.png`、`build/auth/register.png`、`build/auth/home.png`。本轮“完成”指编码及上述本地验证，不包括尚未执行的原生安全存储真机验收；01 和 02 均未自动合并。

测试边界补充：浏览器失败/迟到场景由本地测试代理注入 503 或延迟；失效重登通过实际撤销会话触发，服务端到期边界使用可控时钟测试。另有 2 项模拟 Tauri IPC 的界面恢复测试，验证冷启动网络不确定时可重试恢复已有会话、已撤销会话能转登录；后端请求是真实服务，但这些不是 Android 系统安全存储或真机证明。记录见 build/auth/bridge-result.json。


## 2026-12-16 页面样式与交互修复（#69）

- 修改正式 Vue 客户端的按钮原生外观、SVG 箭头与章节图标、导入记录布局及初次加载、2.5 秒成功浮层。模式摘要将题量与进度读取分离，当前账号/题库页面内缓存模式进度，离页清空、重返重新读取，并隔离迟到响应。导航保留渐变外观，移除实时背景模糊以减少 WebKit 合成负担。
- Windows 本地：`pnpm type-check`、`pnpm build`、`git diff --check` 通过。首次 pnpm 因跨机器依赖目录且非交互退出；以 CI 模式执行冻结锁文件安装后通过，未修改锁文件。
- Chrome 触屏模拟、模拟 API 回归通过：延迟随机模式响应不覆盖章节摘要；切换模式不重复读取题量；返回重验；导入初次加载不显示空记录；320/360/390px 长文件名无横向溢出且操作区至少 44px；删除取消、失败保留题库、成功浮层不占布局且自动关闭；页面无 JS 异常。脚本与截图留本地忽略目录 `build/ui69/`，这些合成数据只验证界面行为，不代表真实资料或服务端验收。
- 当前未在 Mac 编译 iOS 包、未安装 iPhone、未录制真机交互。本轮整页闪烁修复效果须由 Mac 编译安装后复测；iPhone 型号及 iOS 版本待补充，不宣称已消除真机闪烁。未部署、未合并 main。
