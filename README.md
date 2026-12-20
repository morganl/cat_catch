# cat_catch · 多平台视频下载工具

基于 **Tauri 2 + Rust + React** 的桌面视频下载器，项目位置 `D:\dev\cat_catch`。

- **抖音**：沿用 `douyin_dl_tool` 的方案——启动独立配置的无头 Edge，通过 CDP 捕获页面自己请求到的作品详情，取出真实播放地址，再交给 ffmpeg 无损封装（无需 JS 签名，不碰本机浏览器数据）。
- **其余平台**（哔哩哔哩、YouTube、TikTok、快手、小红书、微博等 1000+ 站点）：由内置 `yt-dlp.exe` 解析与下载，`ffmpeg.exe` 合并为 MP4；支持视频 MP4 / 音频 MP3、画质选择、cookies.txt 与 Edge 登录信息回退（沿用本项目 `download.ps1` 的思路）。
- **合并工具**：沿用本项目 `merge.ps1` 的逻辑——选择分离的音视频文件（或整个文件夹），自动识别视频轨与纯音频轨并 `-c copy` 无损合并为 `原文件名_合并.mp4`。
- **界面**：布局参考 `D:\dev\qoder\sausage`（自定义标题栏 + 左侧导航 + 主舞台卡片 + Toast），色调与元素取自 `D:\dev\xw_contest`（`#4d6bfe` 蓝色系、渐变背景、玻璃拟态卡片、宋体标题、胶囊标签）。

## 目录结构

```text
D:\dev\cat_catch
├─ bin\                  内置工具（ffmpeg / ffprobe / yt-dlp），沿用原有目录
├─ downloads\            旧脚本的默认下载目录
├─ download.ps1 / merge.ps1 / *.bat   原有 PowerShell 脚本（保留未动）
├─ ui\                   React + TypeScript 前端
│  ├─ Shell.tsx          外壳（Frame / Rail / Stage / Toasts）
│  ├─ palette.css        蓝色玻璃拟态设计系统
│  ├─ bridge.ts / store.ts / model.ts
│  ├─ parts\             Frame、Rail、Logo、Thumb、Toasts
│  └─ views\             DownloadView、TasksView、MergeView、PrefsView
└─ native\               Rust 桌面宿主
   ├─ tauri.conf.json    Tauri 2 配置（无边框窗口、CSP、资源映射）
   ├─ capabilities\      桌面能力（窗口控制、dialog 插件）
   ├─ icons\             应用图标（make-icons.ps1 生成）
   ├─ src\core.rs        启动、状态与命令注册
   ├─ src\bridge.rs      Tauri 命令（解析 / 下载 / 历史 / 合并 / 剪贴板 / 封面）
   ├─ src\douyin.rs      无头 Edge + 内置 WebSocket CDP 客户端
   ├─ src\ytdlp.rs       yt-dlp 解析、格式选择、进度解析
   ├─ src\ffmpeg.rs      直链下载进度、ffprobe 探测、无损合并
   ├─ src\jobs.rs        下载任务调度与事件推送
   ├─ src\ws.rs          极简 WebSocket 客户端（仅本机调试端口）
   └─ src\paths.rs / vault.rs / media.rs
```

## 开发与构建

需要 Node.js、Rust MSVC 工具链、VS C++ Build Tools 与 WebView2 运行时（本机已具备）。

```bash
npm install
npm run dev        # 启动桌面客户端（Vite + Tauri）
npm run web        # 仅网页开发服务（无原生接口）
npm run build:web  # 类型检查 + 构建前端资源
npm run build:exe  # 构建原生可执行程序（不打包安装器）
npm run build      # 构建 Windows NSIS 安装包
```

产物：

- `native\target\release\cat_catch.exe`（约 113 MB，**单文件即可拷走运行**：ffmpeg / ffprobe / yt-dlp 已压缩内嵌，首次运行自动释放到 `%APPDATA%\dev.catcatch.app\bin`；若 exe 旁边存在完整的 `bin\` 目录则优先使用它）
- `native\target\release\bundle\nsis\` 下的安装包（会把 `bin\` 一并打包，安装后自带工具）

内嵌工具的压缩包位于 `native\vendor\*.exe.gz`（由 `bin\*.exe` 用 `gzip -9` 生成），`embedded.rs` 里的 `BUNDLE_ID` 与文件大小常量需与之一致；更新 `bin\` 中的工具后需重新压缩并重新构建。

## 数据

Windows 数据位于 `%APPDATA%\dev.catcatch.app\`：

- `prefs.json`：保存目录、H.264 偏好、默认画质、cookies 设置。
- `history.json`：下载记录（最多 200 条）。

`CAT_CATCH_DATA_DIR` 可隔离数据目录；`CAT_CATCH_BIN_DIR` 可覆盖工具目录；`EDGE_BIN` 可覆盖 Edge 路径。

## 下载规则说明

- 默认保存目录：`%USERPROFILE%\Downloads\cat_catch`（可在「设置」中修改）。
- 抖音输出文件名：`作者_文案.mp4`（重名时追加作品 ID / 时间戳），与 `douyin_dl.js` 一致。
- yt-dlp 输出文件名：`标题 [id].mp4`（`--windows-filenames`）。
- 需要登录 / 付费的私密视频无法获取；大会员清晰度请在「设置 → 登录凭证」配置 cookies.txt。
