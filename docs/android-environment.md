# Android 开发环境

唯一开发目录为 `E:\shuati`。产品及验收见 [PRD](../PRD.md)，iPhone见 [Mac环境](mac-ios-environment.md)。本文件只保留当前操作和必要边界；旧包哈希、体验版及一次性过程可查Git历史，本机安装包、私人数据与工具未删除。

## 配置与工具

首次准备：创建 `build`，仅在 `build/environment.json` 不存在时从 `config/environment.example.json` 复制并填写真实 `javaHome`。已有配置不要覆盖。

```powershell
. ./scripts/enter-env.ps1
./scripts/check-env.ps1
```

激活仅影响当前进程，新终端重载，不改系统PATH。版本以 [工具清单](../config/android-toolchain.json)、[Rust配置](../rust-toolchain.toml) 和锁文件为准：

| 工具 | 版本/本地位置 |
|---|---|
| Node / pnpm | Node24系列；pnpm10.34.9，`build/tools/node-tools` |
| JDK | 完整JDK21，javaHome必须包含javac |
| Rust/Cargo | 1.99.1含rustfmt/clippy；`build/tools/rustup`、`build/tools/cargo` |
| Android目标 | `aarch64-linux-android` |
| SDK / NDK | API36、BuildTools36.0.0及可能使用的35.0.0；NDK27.0.12077973 |
| CLI / Gradle | TauriCLI2.11.4、Gradle8.14.3、AGP8.11.0 |
| Windows编译 | MSVC BuildTools2022与Windows SDK，检查实际安装位置 |

SDK/NDK/Rust/MSVC与缓存仍有用途，不按冗余删除。工具在 `build/tools`，缓存在 `build/cache`，Rust与界面输出在 `build/cargo-target`、`build/client-public`、`build/client-dist`。克隆不会自动安装外部工具。

Windows须有真实符号链接权限；必要时用户在管理员PowerShell运行 `scripts/enable-windows-devmode.ps1`，其会备份配置，不开设备门户/发现、不自动提权或重启。由 `check-env.ps1` 核验。

## 正式界面、构建与检查

唯一界面在 `apps/android/src`，品牌在 `apps/android/brand`，随机图标在 `apps/android/src/assets`，原生安全区/键盘适配在 `apps/android/MainActivity.kt`。`scripts/prepare-client-assets.mjs` 为dev/build准备品牌与开源声明，不再打包历史体验页面。

```powershell
. ./scripts/enter-env.ps1
pnpm.cmd install --frozen-lockfile
pnpm.cmd type-check
pnpm.cmd build
cargo fmt --all --check
cargo test --locked -p brush-server -p brush-model
```

旧体验源码及过时环境记录在忽略的 `build/retired-ui-preview-20261216` 和Git历史中保留，不是开发目录。生产源码不再依赖它；LICENSE/NOTICE/第三方声明仍被打包。

## 文档解析与本地服务

使用Python3.12。在已有 `build/import06/venv` 时沿用，不重建覆盖；首次可以用已安装uv创建，再准备pip与固定开发依赖：

```powershell
python -m uv venv --python 3.12 build/import06/venv
./build/import06/venv/Scripts/python.exe -m ensurepip
./build/import06/venv/Scripts/python.exe -m pip install -r packages/document-worker/requirements-dev.txt
./scripts/start-document-dev.ps1
```

启动脚本默认18331端口与 `build/import06/manual-data`，设置Python worker、临时目录和锁后构建运行。可用 `-Port`、`-DataDirectory` 指定隔离实例；不用私人数据做破坏性测试。旧DOC依赖转换器，Windows Word COM仅用 `-AllowWordCom` 显式启用，不假设已有Word。

另开终端激活环境，访问健康接口，再运行前端：

```powershell
Invoke-RestMethod http://127.0.0.1:18331/api/v1/health
pnpm.cmd dev
```

Vite的 `/api/v1` 同源代理默认本机18331；自定义端口时先设置 `$env:BRUSH_DEV_API_URL='http://127.0.0.1:其他端口'`。它不启动后端。单独 `cargo run --locked -p brush-server` 默认3000和 `data`，没有脚本的worker环境，不能混淆。浏览器令牌只存页面内存，不能代验Android系统凭据恢复。

回归命令须在依赖和服务二进制就绪后运行，使用隔离数据：

```powershell
./build/import06/venv/Scripts/python.exe -m unittest discover -s packages/document-worker -p test_parser.py
cargo build --locked -p brush-server
./build/import06/venv/Scripts/python.exe packages/server/tests/document_http.py
```

命令存在不代表本轮执行过；合成回归不代替真实资料、图题还原或20秒目标。当前本机服务不等于已部署生产HTTPS或配置模型供应商。

## Android打包与真机

```powershell
. ./scripts/enter-env.ps1
./scripts/build-android.ps1 -ApiBaseUrl http://127.0.0.1:18331
```

打包暂存在 `build/android-auth`，不在其中开发。当前根版本0.3.0对应 `build/releases/brush-questions-auth-0.3.0-arm64-debug.apk`；版本由根package读取，标识仍为 `com.brushquestions.authpreview`，不因结构整理改签名/升级身份。

手机的127.0.0.1指向手机。USB本地测试可在手机授权后使用ADB reverse；生产仅HTTPS，debug回环例外不作为远程明文配置。

```powershell
adb devices
./scripts/check-env.ps1 -RequireDevice
adb reverse tcp:18331 tcp:18331
adb install -r ./build/releases/brush-questions-auth-0.3.0-arm64-debug.apk
```

设备须显示device；unauthorized需手机确认。记录iQOO型号、Android/OriginOS/WebView、版本/签名/哈希，验证系统文件、键盘/返回/安全区、Keystore、登录退出、后台/进程终止和升级。无设备明确待验证，不以浏览器代验。

## 验证边界

`smoke-env.ps1` 离线编译微型ARM64共享库；`smoke-tauri.ps1` 构建无业务最小APK并验签，首次可能下载依赖。历史工具验证不等于本次APK或完整业务通过。

本次结构清理应记录类型/构建、资源及许可证、脚本语法、workspace和引用检查；未重建APK/真机明确待验证。历史安装与截图不自动变成本次提交的证据。

## 排期 01：最小工程

锚点供旧链接使用。固定上游与许可见 [基线清单](../config/upstream-baseline.json)；最小工程是历史阶段，不能把旧“只有健康检查”当作当前路由，实际以 `packages/server/src/lib.rs` 为准。

## 排期 02：注册与登录

新注册账号3～16字符、密码8～24字符，旧账号按兼容规则登录；会话固定7天，退出撤销当前设备。Android加密禁备份及iOS Keychain均需真机验证，浏览器内存登录不能代替。

## 官方来源

- [Tauri前置条件](https://v2.tauri.app/start/prerequisites/)
- [Android工具](https://developer.android.com/studio)
- [Rust](https://rust-lang.org/tools/install/)
- [MSVC BuildTools](https://learn.microsoft.com/en-us/visualstudio/install/use-command-line-parameters-to-install-visual-studio)
