<div align="center">
  <img src="macos/Resources/AppIcon.png" width="92" height="92" alt="Aria Logo" />
  <h1>Aria</h1>
  <p><strong>以 Liquid Glass 视觉语言打造的跨平台现代音乐播放器</strong></p>
  <p>
    统一 Rust 核心与多端原生体验 · 覆盖 Windows / macOS / Linux / Android · 附带面向 AI Agent 的 <code>aria-cli</code>
  </p>

  <p>
    <a href="https://github.com/Genlue/Aria/releases/latest">
      <img src="https://img.shields.io/github/v/release/Genlue/Aria?style=flat-square&color=6366f1&label=Release" alt="Latest Release" />
    </a>
    <a href="https://github.com/Genlue/Aria/actions/workflows/build-mobile-mac.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/Genlue/Aria/build-mobile-mac.yml?style=flat-square&label=CI%20Build" alt="CI Build" />
    </a>
    <img src="https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android-0ea5e9?style=flat-square" alt="Platforms" />
    <img src="https://img.shields.io/badge/Stack-Rust%20%C2%B7%20Tauri%202%20%C2%B7%20SwiftUI%20%C2%B7%20Compose-10b981?style=flat-square" alt="Tech Stack" />
  </p>

  <p>
    <a href="https://github.com/Genlue/Aria/releases">下载安装包</a>
    ·
    <a href="#核心特性">核心特性</a>
    ·
    <a href="#平台支持与技术栈">平台矩阵</a>
    ·
    <a href="#技术架构">技术架构</a>
    ·
    <a href="#aria-cli">Aria CLI</a>
    ·
    <a href="#本地构建">本地构建</a>
  </p>
</div>

---

## 平台支持与技术栈

| 平台 | 前端与渲染 | 音频与底层核心 | 发行产物 | 平台专属特性 |
| :--- | :--- | :--- | :--- | :--- |
| **Windows** | [Leptos](https://leptos.dev/) (WASM) + [GlassDesign](https://github.com/Genlue/GlassDesign) `v0.15.4` | Tauri v2 + `aria-core` | NSIS Setup 安装包、便携 `Aria.exe`、`aria-cli.exe` | 可选左上红绿灯 / 全局顶层右上角自绘液态玻璃三控件胶囊、独立顶栏模糊条、侧栏快捷歌单 |
| **macOS** | 原生 SwiftUI (`macOS 14+`) + [GlassDesign](https://github.com/Genlue/GlassDesign) `v0.15.4` | `AVPlayer` + `JavaScriptCore` | `Aria-*-macOS.dmg`、`aria-cli-*-macOS` | 统一 `GlassTheme` / `.glassSurface` 液态玻璃浮层、菜单栏前景快捷控制图标、静默挂载一键自动更新 |
| **Linux** | Leptos (WASM) + GlassDesign `v0.15.4` | Tauri v2 + `aria-core` | `.deb`、`.AppImage`、`aria-cli` | 完整桌面液态玻璃窗格、自定义玻璃效果档位（完整 / 仅模糊 / 性能优先） |
| **Android** | Jetpack Compose + [GlassDesign](https://github.com/Genlue/GlassDesign) `v0.15.4`（Kyant0 Backdrop + Capsule + `GlassCrystalEffects`） | Media3 ExoPlayer + `aria-uniffi` | 通用签名 `Aria-*-android.apk` | 晶莹光学折射底栏、独立顶栏模糊纱幕与悬浮胶囊、无波纹纯净触控、平板双栏导航、独立收藏缓存 |

---

## 核心特性

### 1. 聚合发现、搜索与自定义音源
- 支持网易云（`wy`）、QQ 音乐（`tx`）、酷狗（`kg`）、酷我（`kw`）排行榜、精选歌单与多平台聚合搜索。
- 支持导入并管理自定义 **LX 音源**，自动在可用音源间回退匹配，也支持手动跨源换源试听与替换曲库失效曲目。

### 2. 沉浸播放舞台与音质控制
- **5 种动态流光背景**：流体弥散（`fluid`）、极光潮汐（`aurora`）、星云旋涡（`vortex`）、声波律动（`pulse`）、棱镜折光（`prism`），支持调节动效强度与流动速度。
- **逐行歌词与排版调校**：支持双语翻译开关、左对齐 / 居中切换、字号、行间距、当前行缩放、远景压暗与渐进柔焦。
- **双封面形态 & 10 段均衡器**：方形专辑封面与黑胶唱片模式持久化保存，全端内置 10 段 EQ 调音器。

### 3. 曲库、快捷歌单与离线缓存
- 统一的「我喜欢」、自建歌单、播放历史/统计与本地音频文件夹扫描。
- **全端「快捷歌单」**：支持将常用歌单置顶，在 macOS/Windows 侧栏、Android 发现页与平板侧栏一键直达或播放。
- **分层缓存策略**：区分在线试听普通缓存（LRU 容量上限）与「收藏/歌单独立离线缓存」，清理普通缓存时可自动保护曲库歌曲。

### 4. 云同步、设置搜索与桌面细节
- **WebDAV 云同步 & 本地备份**：兼容坚果云等 WebDAV 服务，支持按模块勾选备份范围、合并去重或覆盖恢复，以及本地 JSON 导入导出。
- **全端设置项搜索**：macOS 二级侧边栏顶部原生 SwiftUI 检索、Windows 右上角搜索胶囊实时过滤、Android 设置页顶部检索直达。
- **macOS 端体验打磨**：内置应用前景图标菜单栏快捷弹窗（播放控制、音量、快捷歌单、曲名显示开关），以及全自动 `.dmg` 静默解压、替换、推出虚拟磁盘并重启的升级体验。

---

## 技术架构

```mermaid
flowchart TB
    subgraph Core["跨平台核心层 (Rust)"]
        AC["crates/aria-core<br/>音源解析 · 缓存管理 · 本地扫描 · 存储 · WebDAV"]
        AU["crates/aria-uniffi<br/>UniFFI Kotlin 绑定"]
        AC --> AU
    end

    subgraph Desktop["Windows / Linux (Tauri v2)"]
        TA["src-tauri<br/>宿主机服务 · 本地音频代理 · IPC · aria-cli"]
        UI["ui (Leptos WASM)<br/>GlassDesign 液态玻璃界面"]
        AC --> TA
        TA <--> UI
    end

    subgraph Mobile["Android (Kotlin)"]
        AND["android/app<br/>Jetpack Compose · Media3 · AGSL 液态玻璃"]
        AU --> AND
    end

    subgraph Apple["macOS (Swift 5.10+)"]
        MAC["macos/Sources/AriaMac<br/>SwiftUI · AVPlayer · JavaScriptCore · MenuBarExtra"]
    end
```

<details>
<summary>查看仓库目录结构</summary>

```text
Aria/
├── crates/
│   ├── aria-core/          # 核心模型、音源引擎、缓存、本地扫描、存储、WebDAV 备份、IPC
│   └── aria-uniffi/        # Android JNI / Kotlin UniFFI 绑定生成器
├── ui/                     # 桌面端 Leptos WASM UI 与 GlassDesign 样式定制
├── src-tauri/              # Tauri v2 宿主命令、音频文件监听、自动更新、aria-cli 二进制
├── macos/                  # 原生 SwiftUI macOS 工程 (Package.swift / Sources / Tests / DMG 脚本)
├── android/                # Android Gradle 工程 (Compose UI / Media3 播放服务 / Rust 构建脚本)
├── scripts/
│   ├── build.ps1           # Windows 本地构建脚本（WASM UI + Tauri + NSIS Setup + CLI）
│   └── release.ps1         # 全平台发版脚本（同步版本号、本地构建、Git Tag 与 Release 发布）
├── docs/
│   └── ARIA_CLI_SKILL.md   # aria-cli 详细命令行与 AI Agent 操作规范
└── .github/workflows/
    └── build-mobile-mac.yml # 全平台 CI/CD 构建与 Release 资产自动归集
```

</details>

---

## Aria CLI

`aria-cli` 专为终端工作流与外部 AI Agent（如 Antigravity、Claude Code、Codex 等）设计：

- **自动双模切换**：检测到桌面端正在运行时自动通过本地令牌保护的 HTTP/RPC 接口通讯并**实时刷新界面**；未运行桌面端时自动安全读写本地 `library.json`。
- **结构化输出与批量管道**：支持 `--json`、`--compact-tracks`、`--from-stdin` 与 `--dry-run`。

```powershell
# 查看曲库概览与收藏列表
aria-cli --json summary
aria-cli --json --compact-tracks favorites list

# 搜歌并直接写入歌单
aria-cli --json music search "坂本龙一" --limit 10 | aria-cli --json playlist add "深夜钢琴" --from-stdin

# 在线控制正在运行的桌面播放器
aria-cli --json player status
aria-cli --json player next
```

完整参数与 Agent 最佳实践请参阅 [docs/ARIA_CLI_SKILL.md](docs/ARIA_CLI_SKILL.md) 或运行 `aria-cli schema`。

---

## 本地构建

<details>
<summary><strong>Windows / Linux 桌面端 & CLI</strong></summary>

依赖：Rust（含 `wasm32-unknown-unknown` target）、`wasm-bindgen-cli`、`tauri-cli`（v2）；Windows 打包安装包另需 NSIS。

```powershell
# Windows：构建 Release 版 WASM UI、NSIS 安装包、Aria.exe 与 aria-cli.exe（输出至 dist/）
.\scripts\build.ps1

# Windows：快速 Debug 构建（输出至 target/debug/）
.\scripts\build.ps1 -Debug
```

Linux 下构建 `.deb`、`.AppImage` 与 `aria-cli`：

```bash
cargo build -p aria-ui --target wasm32-unknown-unknown --release
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section \
  --out-dir ui/pkg target/wasm32-unknown-unknown/release/aria_ui.wasm
cargo build -p aria --bin aria-cli --release
cargo tauri build --bundles deb,appimage
```

</details>

<details>
<summary><strong>macOS 原生客户端</strong></summary>

依赖：macOS 14+、Xcode / Swift 5.10+ 工具链（打包完整图标资产需含 `actool` 的 Xcode SDK）。

```bash
cd macos

# 运行 Swift 单元测试
swift test

# 构建 Aria.app 与压缩 DMG 安装包（输出至 macos/dist/）
chmod +x scripts/package_dmg.sh
./scripts/package_dmg.sh 1.6.8
```

</details>

<details>
<summary><strong>Android 客户端</strong></summary>

依赖：JDK 17、Android SDK（Platform 35）、Android NDK、`cargo-ndk` 及 Rust Android targets（`aarch64-linux-android`、`armv7-linux-androideabi`、`x86_64-linux-android`）。

```bash
# 1. 编译 Rust UniFFI 原生动态库与 Kotlin 绑定
./android/scripts/build_rust_android.sh   # Windows PowerShell 请使用 ./android/scripts/build_rust_android.ps1

# 2. 编译 Debug / Release APK
cd android
gradle :app:assembleDebug
```

</details>

---

## 发版与 CI/CD

仓库采用 [scripts/release.ps1](scripts/release.ps1) 与 [.github/workflows/build-mobile-mac.yml](.github/workflows/build-mobile-mac.yml) 协同发布：

```powershell
# 自动递增 patch 版本号、同步各端版本清单、构建 Windows 产物、打 v* 标签并发布 GitHub Release
.\scripts\release.ps1 -Notes "版本更新说明"
```

当 `v*` 标签推送至 GitHub 后，CI 将自动并行构建 **Windows / Linux / macOS / Android** 全平台安装包与 `aria-cli` 二进制并归集上传至对应 Release。
