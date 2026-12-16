# 快刷 · Brush-the-questions

把自己的题目文档整理成可练习、可追溯的私人题库。正式客户端使用 Vue 3 / Tauri，连接 Rust/Axum 自托管后端，解析和 OCR 由受控 Python worker 完成。

[产品需求](PRD.md) · [协作规范](AGENTS.md) · [Android 环境](docs/android-environment.md) · [Mac/iPhone 环境](docs/mac-ios-environment.md)

## 当前状态与边界

源码已有账号与私有题库、直接导入任务、多格式解析、来源/图片、练习保存/接管与收藏。当前客观判分仍在前端；服务端权威判分、错题、模考、统计、修订、AI、导出和备份恢复等尚有待完成能力。源码、构建、真实资料效果、真机和发布分别记录，不声明完整 V1 已验收。

以当前正式界面渐进优化，保留黑白风格；历史体验工程已移出当前源码，旧稿可查 Git 历史。Android 保留签名 APK 与 iQOO 验收，当前另已授权优先 iPhone 适配和个人开发安装；两平台分别验收，浏览器不能代替应用。

- 保留原题、原答案、原解析与来源。AI不编题、不补答案、不改标准答案、不评分简答。
- 导入检查并保存成功后直接生成题库，不强制逐题校对；疑点可见，缺答案和阻断异常限制用途。
- 原始提取、人工修订、快照与AI输出分层；服务器是跨设备权威，重试不覆盖人工修改。
- 注册账号相互隔离；模型Key仅后端管理，原件、图片、任务与下载均私有。

## 开发入口

在 `E:\shuati` 的 PowerShell 中按环境说明准备工具与本机配置：

```powershell
. ./scripts/enter-env.ps1
pnpm.cmd install --frozen-lockfile
pnpm.cmd type-check
pnpm.cmd build
cargo test --locked -p brush-server -p brush-model
```

文档解析 Python 环境准备好后运行 `./scripts/start-document-dev.ps1` 启动本地后端；另开终端激活环境并运行 `pnpm.cmd dev`。开发服务把 `/api/v1` 代理到 `http://127.0.0.1:18331`，自定义端口时在启动Vite前设置 `BRUSH_DEV_API_URL`。未启动后端时，能打开页面不等于能登录或导入。

Android 构建使用 `scripts/build-android.ps1`，iPhone 使用 `scripts/build-ios.sh`；系统选择器、签名、安全存储和真机连接步骤见环境说明。手机上的回环地址指向手机自身，不是电脑。

## 项目结构

| 路径 | 用途 |
|---|---|
| `apps/android/src`、`brand` | 唯一正式Vue界面、实际资源及品牌源文件 |
| `apps/android/src-tauri` | Tauri配置/桥接；同应用的MainActivity.kt保留Android安全区/键盘适配 |
| `packages/server` | Axum API、SQLite迁移、私有数据及任务 |
| `packages/document-worker` | 解析/OCR、固定依赖与解析回归 |
| `packages/model`、`packages/shared` | Rust/TypeScript共享题型与模型 |
| `packages/ios-native` | iPhone系统文件与Keychain桥接 |
| `packages/vendor/wry` | 仍被Cargo引用的iOS兼容补丁及许可证 |
| `scripts`、`config`、`docs` | 当前环境、构建与版本/配置示例 |
| `build` | 忽略的工具、构建、缓存、诊断与旧稿归档，不是开发副本 |

本机BMad运行时、机器配置和输出 `_bmad/`、`_bmad-output/` 保留并忽略；项目需求仍以根PRD和GitHub Issue为入口。克隆不会自动安装SDK或BMad。

## 协作与开源

保留正式 `main`，任务用独立中文分支及关联Issue的PR；用户已授权范围可连续开发和使用依赖草稿PR，仍由用户验收并人工合并。临时材料、私人题库、原件、备份与密钥不提交。优化顺序见 [PRD第23节](PRD.md#23-分批交付风险与待决策项)。

基于 [Exameow](https://github.com/heshengtao/exameow) 固定提交 `17246a51fa81463b51bdedb62371f6a7e7c477d0` 选择性复用。保留 [LICENSE](LICENSE)、[NOTICE](NOTICE)、[第三方声明](THIRD_PARTY_LICENSES.csv)，并随正式资源打包；来源与差异见 [基线清单](config/upstream-baseline.json)。
