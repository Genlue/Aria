# Aria

Aria 是一款跨平台现代音乐播放器，围绕统一核心引擎与原生/半透明 **Liquid Glass（液态玻璃）** 视觉语言打造，覆盖 **Windows、macOS、Linux、Android** 四端，并提供面向自动化与 AI Agent 的命令行工具 `aria-cli`。

---

## 核心特性

- **多平台聚合发现与搜索**：支持网易云（`wy`）、QQ 音乐（`tx`）、酷狗（`kg`）、酷我（`kw`）榜单、热门歌单与聚合搜索，并支持导入与管理自定义 **LX 音源**、跨源换源匹配。
- **沉浸播放与逐行歌词**：流体弥散 / 极光潮汐 / 星云旋涡 / 声波律动 / 棱镜折光 5 种动态背景、方形封面与黑胶唱片切换、逐行歌词与双语翻译、字号/行距/柔焦/景深调节，以及 **10 段均衡器（EQ）**。
- **曲库、快捷歌单与本地音乐**：支持「我喜欢」、自建歌单、**快捷歌单置顶**、本地音频文件夹扫描、音频下载与独立的收藏/歌单离线缓存策略。
- **WebDAV 云同步与本地备份**：兼容坚果云等 WebDAV 服务，支持自定义备份范围与合并/覆盖恢复，也可导出/导入 JSON 备份。
- **全端设置搜索**：macOS 二级侧边栏顶部原生检索、Windows 顶栏全局搜索胶囊、Android 设置页顶部检索直达。
- **各端专属体验**：
  - **Windows / Linux（Tauri + Leptos + GlassDesign）**：支持在**左上角红绿灯**与**右上角自绘全局液态玻璃三控件胶囊**间切换窗口控件样式；侧栏快捷歌单、悬浮胶囊顶栏与全局快捷键。
  - **macOS（原生 SwiftUI）**：提供基于应用图标前景的**菜单栏快捷控制图标**（支持开关、模板/原色外观与曲名显示调节）及**一键自动更新**（静默挂载 DMG、替换应用、自动推出虚拟磁盘并重启）。
  - **Android（Jetpack Compose + UniFFI）**：自研 AGSL/RenderEffect 液态玻璃底栏（支持按住与横向滑动实时光学折射）、胶囊式分页、平板双栏适配及后台音频服务。
- **Aria CLI（`aria-cli`）**：支持在线 RPC（实时刷新桌面界面）与离线直写双模，提供 `--json`、批量管道及歌单/曲库/播放器控制，详见 [ARIA_CLI_SKILL.md](docs/ARIA_CLI_SKILL.md)。

---

## 项目结构

```text
Aria/
├── crates/
│   ├── aria-core/          # 跨平台 Rust 核心（音源解析、缓存、本地扫描、存储、WebDAV 备份）
│   └── aria-uniffi/        # 面向 Android 的 UniFFI Rust 绑定
├── ui/                     # 桌面端前端（Rust/WASM + Leptos + GlassDesign）
├── src-tauri/              # 桌面端 Tauri v2 宿主与 aria-cli 二进制入口
├── macos/                  # macOS 原生 SwiftUI 客户端（AriaMac）及 DMG 打包脚本
├── android/                # Android 原生客户端（Kotlin + Jetpack Compose + Media3）
├── scripts/
│   ├── build.ps1           # Windows 本地构建脚本（WASM UI + Tauri + NSIS + CLI）
│   └── release.ps1         # 全平台发版脚本（同步版本号、本地构建、打 Tag、推送 Release）
├── docs/
│   └── ARIA_CLI_SKILL.md   # aria-cli 命令行与 AI Agent 使用指南
└── .github/workflows/
    └── build-mobile-mac.yml # CI/CD：自动构建 Windows / Linux / macOS / Android 产物并发布 Release
```

---

## 本地构建与开发

### 1. Windows / Linux 桌面端 & CLI

环境要求：Rust 工具链（含 `wasm32-unknown-unknown` target）、`wasm-bindgen-cli`、`tauri-cli`（v2）。

```powershell
# Windows：全量构建 WASM UI、NSIS 安装包、Aria.exe 与 aria-cli.exe
.\scripts\build.ps1

# 仅 Debug 编译桌面端与 CLI
.\scripts\build.ps1 -Debug
```

Linux 下可使用 Workspace 与 Tauri CLI 构建 `.deb` / `.AppImage` 与 `aria-cli`：

```bash
cargo build -p aria-ui --target wasm32-unknown-unknown --release
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section \
  --out-dir ui/pkg target/wasm32-unknown-unknown/release/aria_ui.wasm
cargo build -p aria --bin aria-cli --release
cargo tauri build --bundles deb,appimage
```

### 2. macOS 原生客户端

环境要求：macOS 14+、Xcode / Swift 5.10+ 工具链（打包含完整 Liquid Glass 图标需 Xcode 26 SDK / `actool`）。

```bash
cd macos

# 运行单元测试
swift test

# 构建 Aria.app 与 DMG 安装包
chmod +x scripts/package_dmg.sh
./scripts/package_dmg.sh 1.6.8
```

### 3. Android 客户端

环境要求：JDK 17、Android SDK（Platform 35）、Android NDK、`cargo-ndk` 与 Rust Android targets（`aarch64-linux-android`、`armv7-linux-androideabi`、`x86_64-linux-android`）。

```bash
# 1. 编译 Rust UniFFI 动态库与 Kotlin 绑定
./android/scripts/build_rust_android.sh   # Windows 下可使用 android/scripts/build_rust_android.ps1

# 2. 使用 Gradle 编译 APK
cd android
gradle :app:assembleDebug
```

---

## 发布流程

项目通过 [scripts/release.ps1](scripts/release.ps1) 与 [.github/workflows/build-mobile-mac.yml](.github/workflows/build-mobile-mac.yml) 联动发版：

```powershell
# 自动递增 patch 版本号、同步各平台配置、构建 Windows 产物、提交并推送 v* 标签与 Release
.\scripts\release.ps1 -Notes "版本更新说明"
```

推送 `v*` 标签后，GitHub Actions 会自动并行构建 Windows、Linux、macOS 与 Android 产物并统一上传至对应的 GitHub Release。
