# Mac 与 iPhone 开发环境

对应 Issue #38。Android 构建继续使用原 Windows 脚本；同一份 Vue/Rust 源码通过 Git 分支协作。

## 本机工具

- 完整 Xcode 安装于 `/Applications/Xcode.app`，需要 iPhoneOS SDK。Apple 账户在 Xcode 设置中登录。
- Homebrew 使用标准目录 `/opt/homebrew`；Node 24 使用 `node@24`，Python 使用 `python@3.12`。
- 项目指定 pnpm 10.34.9，安装于用户目录：`npm install --prefix "$HOME/.local/share/brush-tools" pnpm@10.34.9`。
- Rust 固定 1.99.1，Mac 需要 `aarch64-apple-darwin` 标准库，iPhone 需要 `aarch64-apple-ios`，Apple 芯片模拟器需要 `aarch64-apple-ios-sim`。
- XcodeGen 用于生成 Xcode 工程；CocoaPods 与 Ruby 用于工程依赖；libimobiledevice 用于设备通信。
- 本机 XcodeGen 位于忽略的 `build/mac-tools/xcodegen/xcodegen/bin`，可以通过 Homebrew 在其他 Mac 安装。
- CocoaPods 使用 Homebrew portable Ruby 与用户 Gem 目录；脚本加载相应路径。`mac-tools` 包装脚本仅跳过 Tauri 每次初始化时的可选软件更新查询，安装、版本检查和编译仍实际执行。

在项目根目录执行：

```bash
source scripts/mac-env.sh
bash scripts/check-mac-env.sh
pnpm install --frozen-lockfile
pnpm build
cargo test --locked -p brush-server -p brush-model
```

`.gitattributes` 统一源代码为 LF，PowerShell 文件在检出时使用 CRLF。生成工程、依赖、机器配置、证书、私有资料和数据库不提交。

## iPhone 构建与安装

复制 `config/ios.local.env.example` 为 `config/ios.local.env`，填入个人或组织的 Team ID；签名密钥由 Xcode/钥匙串管理，不放入配置文件。手机需解锁、信任这台 Mac 并开启开发者模式。

```bash
bash scripts/build-ios.sh
```

生成工程位于 `apps/android/src-tauri/gen/apple`，不作为源代码维护。原生功能的源文件位于 `packages/ios-native`，初始化后由 Tauri 构建脚本链接 Swift 包。

客户端 API 地址通过编译时的 `BRUSH_API_BASE_URL` 指定。发布构建只接受 HTTPS；debug 允许回环地址 HTTP。iPhone 的 `127.0.0.1` 指向手机，不指向 Mac。没有已配置的服务端时，应用可以安装并查看首页，但注册、登录和导入会显示无法连接，不能描述为业务可用。

当前提供的是本机个人团队开发安装流程，未上架 App Store。安装、签名、启动和功能验证必须分别记录，不能把编译成功当作已安装或跨设备续做已完成。练习与跨设备续做尚依赖其他 Issue。

## 文档解析环境

当前源码已包含 packages/document-worker，可在 `build/mac-venv` 建立 Python 虚拟环境并安装 `packages/document-worker/requirements.txt`。OCR 依赖随该文件安装；旧 DOC 转换需要 LibreOffice，可通过 `BRUSH_SOFFICE=/Applications/LibreOffice.app/Contents/MacOS/soffice` 指定。

根目录执行 `bash scripts/start-document-dev.sh` 启动默认18331端口的解析服务，再执行 `pnpm dev`。Vite将 `/api/v1` 代理到本机后端，自定义端口用 `BRUSH_DEV_API_URL`；旧检查点和备份不再作为新开发入口，已有stash/私人数据保留。

## 当前验证和限制

2026-12-12，个人开发团队签名的 iOS 包已安装到 iPhone 17，并验证可进入题库首页。设备描述文件有效至 2026-12-18，过期后需要重新签名安装。当前没有配置业务服务器地址，登录、导入、Keychain 的真机闭环及跨设备续做仍待验证。Colima 和 Docker CLI 已安装，但虚拟机镜像下载尚未完成，Docker 服务待验证。

为解决 iOS 27 启动崩溃，本项目暂时固定内置 `wry` 0.55.1 源码，iOS 上跳过可能触发系统异常的 WebKit 版本查询；其许可证保留在内置目录。Swift 桥接库锁定为 1.0.9。后续升级前应检查上游修复并重新验证真机。
