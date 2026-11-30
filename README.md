<div align="center">

# Brush-the-questions

**把自己的题目文档，整理成随时能练的个人题库。**

Android 应用 · 原题导入 · 按需编辑 · 服务器同步 · 按需 AI 讲解

[产品需求](PRD.md) · [开发环境](docs/android-environment.md) · [协作规范](AGENTS.md)

</div>

> **项目阶段：01 框架待复核；02 注册登录已在独立依赖分支实现，真机验收待完成。**
>
> 已建立 Vue 3 / TypeScript / Tauri Android 客户端、Axum 健康检查服务和共享题型枚举，固定 Exameow 基线并保留开源声明。定版界面仍为示例/本地体验；02 已实现本地注册登录服务与按需登录交互；服务器题库与同步尚未实现。验证与设备验收状态见 [环境说明](docs/android-environment.md#排期-01最小工程)。

## 项目介绍

Brush-the-questions 是基于 [Exameow](https://github.com/heshengtao/exameow) 规划的个人刷题应用。目标是将已有的 PDF、Word、Excel 题目资料整理成可管理、可练习、可追溯的个人题库，减少手工录题和不同设备之间反复搬资料的工作。

首版交付可安装的 **Android APK**，以 iQOO 手机进行后续真机验证。界面随安装包交付，题库、答题记录、错题与收藏统一保存在个人服务器；iOS 支持安排在后续阶段。

**产品始终保留文档原题和原答案。** AI 用于提取已有题目与解释已确认的参考答案；缺答案保持空缺，经人工补录和确认后才能参与判分。

## 计划提供的能力

以下均为产品规划，**当前尚未实现**。完整规则和验收条件见 [PRD](PRD.md)。

| 能力 | 计划体验 |
|---|---|
| 文档导入 | 支持 PDF、DOCX、XLSX；扫描 PDF 经 OCR 后进入预览 |
| 原题校对 | 对照原件核对题干、选项、答案、章节与图片，标记遗漏、歧义和疑似重复 |
| 题库管理 | 题库命名、章节分类、搜索、编辑、确认删除与导入导出 |
| 日常练习 | 顺序、随机、章节、背题和收藏练习，提供答题卡与逐题保存 |
| 错题复习 | 自动收录错题、重练、人工移出，默认连续答对三次后移出 |
| 限时模考 | 按已确认题目组卷，服务端记录截止时间，交卷后查看结果 |
| AI 讲解 | 用户主动点击生成，独立标注和保存，保留原解析及人工修订 |
| 服务器同步 | 同一账号在不同客户端恢复已保存的进度、错题和收藏 |

计划使用流程：

```mermaid
flowchart LR
    A[上传题目文档] --> B[解析 / OCR / 原题提取]
    B --> C[自动质量检查与异常标记]
    C --> D[直接生成题库]
    D --> E[练习 / 错题复习 / 模考]
    E --> F[按需 AI 讲解]
```

## 原题与数据规则

- **答案有来源。** 保留原文件和题目、答案的定位信息；集中答案匹配不确定时提示校对。
- **缺答案不猜测。** 缺少有效参考答案的题标为“待补充”，可背题，不自动判分或调用标准答案型讲解。
- **人工修改受保护。** AI 返回和导入重试不能覆盖已确认题库或人工修订。
- **讲解单独保存。** 原答案、原解析、人工参考答案和 AI 讲解分别管理。
- **服务器保存进度。** 手机只在收到服务器确认后显示已保存；完整离线答题与离线合并不属于首版范围。
- **资料保持私有。** 后端计划统一保护登录、文件和 AI 接口；API Key 由服务器保存和使用。

## 技术方案

| 层次 | 选型 | 当前状态 |
|---|---|---|
| 应用界面 | Vue 3、TypeScript | 已接入最小工程与既有定版体验入口；业务待接通 |
| 手机应用 | Tauri / Android | 独立应用骨架与构建脚本已建立；真机业务待验收 |
| 业务后端 | Rust、Axum | 健康检查与账号注册/登录/退出，其他业务及上游 AI / MCP / 公开考试入口未挂载 |
| 数据保存 | SQLite + 持久化文件目录 | 计划保存题库、记录、原件及图片，尚未实现 |
| AI 接入 | 后端调用可配置供应商 | 提取与讲解接口分离，尚未实现 |
| 后续部署 | Docker Compose、HTTPS | 后端部署阶段使用，当前未配置 |
| 环境辅助 | PowerShell | 当前已提交的环境激活与验证脚本 |

上游基线、可复用能力和需要补齐的服务器功能见 [PRD 第 19 节](PRD.md#19-技术方案与上游改造)。

### 为什么 GitHub 显示 PowerShell？

GitHub 的 Languages 栏根据仓库中已提交的代码文件统计。项目初期主要代码是 `scripts/` 中的 `.ps1` 环境脚本，曾显示 PowerShell。当前功能分支已接入 Vue、TypeScript 和 Rust 最小工程；默认分支的统计会在合并后随实际文件更新。

这反映的是仓库当前内容；项目的应用与后端选型见上表。业务源码推送并合并到默认分支后，统计会随实际代码更新。统计机制参见 [GitHub 官方说明](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-repository-languages)。

## 当前进展

| 阶段 | 状态 |
|---|---|
| Android 首版需求、AI 边界与验收清单 | 文档已整理，需求待评审 |
| Node / JDK / Rust / Android SDK、NDK / MSVC | 环境已配置并验证 |
| Windows 符号链接、ARM64 原生编译 | 已通过 |
| 最小 Tauri APK 打包与签名校验 | 已通过，仅环境测试包 |
| Exameow 固定基线与最小框架 | 排期 01 已接入；验证和用户验收见环境说明 |
| 注册登录与会话 | 02 独立依赖分支已实现并做本地验证；Keystore 真机读写待验收 |
| 题库存储与刷题业务 | 按后续 Issue 逐项开发 |
| 真实文档、服务器同步与 iQOO 业务验收 | 待执行 |

环境验证通过不代表导入、判分、同步或 AI 功能已完成。目前没有正式应用下载，也未部署可用的刷题服务。

## 环境使用

按 [Android 环境文档](docs/android-environment.md) 安装并定位外部工具、准备本机配置后，在项目根目录打开 PowerShell：

```powershell
# 激活当前终端的项目环境
. ./scripts/enter-env.ps1

# 检查工具与符号链接权限
./scripts/check-env.ps1

# 验证原生编译与最小 APK 打包
./scripts/smoke-env.ps1
./scripts/smoke-tauri.ps1
```

克隆仓库不会自动安装 SDK、NDK、JDK 或 MSVC。具体版本、目录、配置示例和真机连接方法以环境文档为准。

## 最小工程使用

准备 Android 环境后，在项目根目录执行：

```powershell
. ./scripts/enter-env.ps1
pnpm.cmd install --frozen-lockfile
pnpm.cmd build
cargo test --locked
cargo run --locked -p brush-server
# 另开终端构建 Android 框架预览包
./scripts/build-android.ps1
```

服务默认仅监听 `127.0.0.1:3000`，健康检查为 `/api/v1/health`；另有账号 API，题库等业务尚未接通。界面开发使用 `pnpm.cmd dev`。构建产物、日志和 Android 生成工程均在已忽略的 `build/`；依赖在已忽略的 `node_modules/`。安装包为开发调试签名，不是正式发布包。02 包名为 `com.brushquestions.authpreview`，本地连接步骤见环境说明；应用先进入首页，访问导入/个人功能时才登录。

## 仓库内容

```text
Brush-the-questions/
├── README.md                   项目首页与阶段说明
├── PRD.md                      当前产品需求与验收标准
├── AGENTS.md                   项目协作与安全规范
├── config/                     工具版本与本机配置示例
├── docs/android-environment.md 当前环境使用说明
├── apps/android/               Vue / Tauri Android 最小客户端
├── apps/android-preview/       已定版体验界面与设计图
├── packages/                   共享题型枚举、Rust 模型和 Axum 服务
├── Cargo.toml / Cargo.lock     Rust workspace 与锁文件
├── pnpm-workspace.yaml         前端工作区；依赖由 pnpm-lock.yaml 固定
├── LICENSE / NOTICE            许可证与上游归属
├── scripts/                    环境激活、检查和构建验证脚本
│   └── fixtures/               最小检查工程的依赖锁文件
└── rust-toolchain.toml          固定 Rust 工具链版本
```

工具安装目录、缓存、日志和测试 APK 保存在本地已忽略的 `build/` 中。密钥、私人题库、原文件、数据库及旧草稿不提交到 GitHub。

`main` 是正式主分支和 GitHub 默认分支；其他分支使用说明用途的中文名称。功能及文档修改通过独立分支提交，由用户决定合并到 `main`。

## 后续实施顺序

1. 固定并引入上游源码，建立个人登录、服务器存储与最小导入练习闭环。
2. 补齐 PDF / DOCX、集中答案、图片、OCR 和人工校对流程。
3. 完成各类练习、错题、收藏、AI 讲解与跨客户端续做。
4. 完成模考、导出、备份恢复、服务器部署及 iQOO 真机验收。

具体依赖、范围和发布门槛以 [PRD](PRD.md) 为准；目前按 GitHub Issue 逐项实现；上一项经用户复核并合并后再开始下一项。

## 上游与开源声明

本项目基于 [heshengtao/exameow](https://github.com/heshengtao/exameow) 的公开架构与移动应用能力规划改造，感谢原项目作者和贡献者。

Exameow 采用 Apache-2.0。当前固定基线为 `17246a51fa81463b51bdedb62371f6a7e7c477d0`，只选择性复用题型枚举和最小框架。原始 `LICENSE`、`THIRD_PARTY_LICENSES.csv` 保留，归属见 `NOTICE`，文件来源、原始哈希、修改与停用入口清单见 `config/upstream-baseline.json`。上游导入、练习、AI 与服务器业务模块尚未引入。
