# Aria CLI — 外部 AI Agent 操作指南

`aria-cli` 是 Aria 音乐播放器的命令行接口，专为外部 AI Agent（如 Claude Code、Codex、OpenClaw、Antigravity 等）设计，无需内置 AI 即可操作 Aria 的歌单、收藏、本地音乐、在线搜歌、歌词提取与播放状态。

## 运行模式（自动双模）

- **在线模式（Aria 窗口已打开）**：自动读取 `%APPDATA%\Aria\ipc.json` 通过本机受令牌保护的 HTTP/RPC 接口操作，修改后**实时刷新 Aria 界面**，不会与前端状态冲突。
- **离线模式（Aria 未运行）**：自动原子读写 `%APPDATA%\Aria\library.json`。
- 可通过 `--online` 强制要求在线模式，或 `--offline` 强制离线模式。

## 推荐给 AI Agent 的最佳实践

1. **总是加上 `--json`**（可再加 `--compact` 压缩空白），获得结构化 JSON 输出和错误对象 `{"ok":false,"error":"..."}`。
2. **读取列表时加上 `--compact-tracks` 或 `--fields source,id,name,artist,album,durationMs`**，过滤掉冗长的 `extra` 与封面 URL，大幅节省上下文 Token。
3. **批量操作优先用 `--from-stdin`**，避免循环调用几十次进程。
4. **破坏性操作前可加 `--dry-run`** 预览影响行数。
5. 运行 `aria-cli schema` 可一次性获取全部命令与参数说明。

## 常用工作流示例

### 1. 获取全局概览与待分类歌曲
```powershell
aria-cli --json summary
aria-cli --json --compact-tracks favorites list
aria-cli --json --compact-tracks local list
aria-cli --json --compact-tracks history list --limit 50
```

### 2. 借助歌词判断语种/情绪再分类
```powershell
aria-cli --json track lyric wy:5257138
```

### 3. 创建歌单并从“我喜欢的音乐”批量分拣
```powershell
aria-cli --json playlist create "深夜治愈"
aria-cli --json playlist copy favorites "深夜治愈" --track wy:5257138 --track tx:0039MnYb0qxYhV
# 或者移动（从原位置移除并放入新歌单）：
aria-cli --json playlist move favorites "深夜治愈" --track wy:5257138
```

### 4. 在线搜歌并直接建歌单
```powershell
aria-cli --json music search "坂本龙一" --source wy --limit 10
aria-cli --json music search "Lo-fi" --limit 10 | aria-cli --json playlist add "深夜编码" --from-stdin
```

### 5. 歌单整理、去重、排序与导出/导入
```powershell
aria-cli --json playlist dedup "深夜编码"
aria-cli --json playlist sort "深夜编码" --by artist
aria-cli playlist export "深夜编码" --format m3u8 --out ./night.m3u8
aria-cli --json playlist import ./night.m3u8 --name "深夜编码备份"
```

### 6. 修复歌单里无法播放的曲目
```powershell
aria-cli --json track fallback wy:5257138
aria-cli --json track replace wy:5257138 --with-json '{"id":"0039MnYb0qxYhV","source":"tx",...}'
```

### 7. 读取当前播放并控制播放器（仅在线模式）
```powershell
aria-cli --json player status
aria-cli --json player play-playlist "深夜编码"
aria-cli --json player next
```
