目录内容
    D:\dev\cat_catch
    ├─ bin\
    │  ├─ ffmpeg.exe / ffprobe.exe   9.0.2
    │  └─ yt-dlp.exe                 2026.10.26
    ├─ downloads\                    下载的视频默认存这里
    ├─ 一键合并.bat                  拖文件进去 → 无损合并
    └─ 下载并合并.bat                拖链接进去 / 双击粘贴链接 → 下载+自动合并
   用法
   1. 猫抓已下好音视频两文件：把这两个文件一起拖到 一键合并.bat 上，几秒输出
   <原文件名>_合并.mp4。也可以拖整个文件夹（自动挑第一个视频轨 + 第一个纯音频轨），或只拖一个文件（自动转封装成 MP4）。
   2. 直接给 B 站链接：把链接拖到 下载并合并.bat 上，或双击后粘贴链接回车。自动选 1080P、优先 H.264（PPT
   兼容性最好，避免默认拿到 AV1），下完自动合并并打开 downloads 文件夹。

   登录与清晰度
   - 目前无登录也能拿到不少视频的 1080P；1080P+ / 大会员内容需要登录。
   - 我实测你这台机器上 Edge 的 Cookie 库被占用（Could not copy Chrome cookie database），所以脚本的 Edge
   读取会失败并自动降级。要稳定拿高清晰度，用 cookies.txt 方案：
     1. Edge 安装扩展「Get cookies.txt LOCALLY」（需在 edge://extensions 打开“允许其他应用商店的扩展”）。
     2. 登录 bilibili.com，导出 cookies 保存为 D:\dev\cat_catch\cookies.txt。
     3. 脚本会优先使用它，失效再退回 Edge / 无登录。
   - cookies.txt 等同登录凭证，别外传。

   已验证：合成音视频合并、文件夹/单文件/拖拽三种入口、真实 B 站链接下载合并（输出含 H.264 视频轨 + AAC
   音频轨）。快手不被 yt-dlp 支持，用猫抓下载后拖进 一键合并.bat 即可；抖音 yt-dlp 有支持但风控较严，失败就用猫抓。

   素材记得只做课堂内部使用，归档时保留原链接和作者信息