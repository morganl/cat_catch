import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  FolderOpen,
  Info,
  RotateCcw,
  ShieldCheck,
  SlidersHorizontal,
  Wrench,
} from "lucide-react";
import { useStore } from "../store";

export default function PrefsView() {
  const prefs = useStore((s) => s.prefs);
  const meta = useStore((s) => s.meta);
  const savePrefs = useStore((s) => s.savePrefs);
  const toast = useStore((s) => s.toast);
  const [saveDir, setSaveDir] = useState(prefs.save_dir);
  const [cookiesFile, setCookiesFile] = useState(prefs.cookies_file);

  useEffect(() => {
    setSaveDir(prefs.save_dir);
  }, [prefs.save_dir]);
  useEffect(() => {
    setCookiesFile(prefs.cookies_file);
  }, [prefs.cookies_file]);

  const effectiveDir = prefs.save_dir.trim() || meta?.default_save_dir || "—";

  const pickSaveDir = async () => {
    try {
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked === "string") {
        setSaveDir(picked);
        await savePrefs({ save_dir: picked });
      }
    } catch (err) {
      toast(typeof err === "string" ? err : "选择文件夹失败", "err");
    }
  };

  const pickCookies = async () => {
    try {
      const picked = await open({
        multiple: false,
        filters: [{ name: "cookies.txt", extensions: ["txt"] }],
      });
      if (typeof picked === "string") {
        setCookiesFile(picked);
        await savePrefs({ cookies_file: picked });
      }
    } catch (err) {
      toast(typeof err === "string" ? err : "选择文件失败", "err");
    }
  };

  return (
    <div className="stack prefs-page">
      <div className="view-head">
        <div>
          <span className="eyebrow">PREFERENCES · 偏好设置</span>
          <h1>设置</h1>
          <p className="sub">下载位置、画质偏好与登录凭证，修改后自动保存</p>
        </div>
      </div>

      <section className="card prefs-section">
        <div className="settings-section-title">
          <div className="prefs-section-icon">
            <FolderOpen size={20} />
          </div>
          <div>
            <h2>下载位置</h2>
            <p>下载完成的视频与音频默认保存在这个文件夹</p>
          </div>
        </div>
        <div className="row wrap">
          <input
            className="input grow prefs-path-input"
            value={saveDir}
            placeholder={meta?.default_save_dir ?? "留空则使用默认下载目录"}
            onChange={(e) => setSaveDir(e.target.value)}
            onBlur={() => {
              if (saveDir.trim() !== prefs.save_dir) void savePrefs({ save_dir: saveDir.trim() });
            }}
          />
          <button className="btn btn-ghost" onClick={() => void pickSaveDir()}>
            <FolderOpen size={15} /> 选择文件夹
          </button>
          <button
            className="btn btn-ghost"
            onClick={() => {
              setSaveDir("");
              void savePrefs({ save_dir: "" });
            }}
            disabled={!prefs.save_dir}
          >
            <RotateCcw size={15} /> 恢复默认
          </button>
        </div>
        <div className="prefs-path">当前保存位置：{effectiveDir}</div>
      </section>

      <section className="card prefs-section">
        <div className="settings-section-title">
          <div className="prefs-section-icon">
            <SlidersHorizontal size={20} />
          </div>
          <div>
            <h2>下载偏好</h2>
            <p>调整视频编码与默认清晰度</p>
          </div>
        </div>
        <div className="pref-row">
          <div className="pref-copy">
            <div className="pref-title">优先 H.264 编码</div>
            <p className="desc">兼容性最好，避免默认拿到 AV1 / VP9 导致部分播放器或 PPT 无法播放（仅影响 yt-dlp 平台）</p>
          </div>
          <label className="switch">
            <input
              type="checkbox"
              checked={prefs.prefer_h264}
              onChange={(e) => void savePrefs({ prefer_h264: e.target.checked }, true)}
            />
            <span className="track" />
          </label>
        </div>
        <div className="pref-row">
          <div className="pref-copy">
            <div className="pref-title">默认画质</div>
            <p className="desc">解析后自动为每条结果预选对应清晰度，也可以在解析结果里单独调整</p>
          </div>
          <div className="pref-control">
            <select
              className="select"
              value={prefs.default_quality}
              onChange={(e) => void savePrefs({ default_quality: e.target.value }, true)}
            >
              <option value="best">最高画质</option>
              <option value="1080">1080P</option>
              <option value="720">720P</option>
            </select>
          </div>
        </div>
      </section>

      <section className="card prefs-section">
        <div className="settings-section-title">
          <div className="prefs-section-icon">
            <ShieldCheck size={20} />
          </div>
          <div>
            <h2>登录凭证</h2>
            <p>部分清晰度（大会员 / 1080P+ 等）需要登录后获取</p>
          </div>
        </div>
        <div className="pref-row">
          <div className="pref-copy">
            <div className="pref-title">cookies.txt 文件</div>
            <p className="desc">用浏览器扩展「Get cookies.txt LOCALLY」导出登录站点的 cookies 保存为 txt，脚本会优先使用它</p>
          </div>
          <div className="row">
            <input
              className="input input-sm cookies-input"
              value={cookiesFile}
              placeholder="未选择"
              onChange={(e) => setCookiesFile(e.target.value)}
              onBlur={() => {
                if (cookiesFile.trim() !== prefs.cookies_file) void savePrefs({ cookies_file: cookiesFile.trim() });
              }}
            />
            <button className="btn btn-ghost btn-sm" onClick={() => void pickCookies()}>
              选择文件
            </button>
          </div>
        </div>
        <div className="pref-row">
          <div className="pref-copy">
            <div className="pref-title">读取 Edge 浏览器登录信息</div>
            <p className="desc">没有 cookies.txt 时尝试直接读取本机 Edge 的登录状态；Edge 正在运行或 Cookie 库被占用时可能失败，失败会自动退回不登录下载</p>
          </div>
          <label className="switch">
            <input
              type="checkbox"
              checked={prefs.use_edge_cookies}
              onChange={(e) => void savePrefs({ use_edge_cookies: e.target.checked }, true)}
            />
            <span className="track" />
          </label>
        </div>
        <div className="notice">cookies.txt 等同于你的登录凭证，请不要外传或分享给他人。</div>
      </section>

      <section className="card prefs-section">
        <div className="settings-section-title">
          <div className="prefs-section-icon">
            <Wrench size={20} />
          </div>
          <div>
            <h2>工具与环境</h2>
            <p>内置下载引擎与运行环境状态</p>
          </div>
        </div>
        <div className="stat-rows">
          <div className="stat-row">
            <span className="label">yt-dlp</span>
            <span className="value">{meta?.ytdlp_version ?? "—"}</span>
          </div>
          <div className="stat-row">
            <span className="label">ffmpeg</span>
            <span className="value">{meta?.ffmpeg_version ?? "—"}</span>
          </div>
          <div className="stat-row">
            <span className="label">Microsoft Edge（抖音解析）</span>
            <span className="value small">{meta?.edge_path ?? "—"}</span>
          </div>
          <div className="stat-row">
            <span className="label">工具目录</span>
            <span className="value small">{meta?.bin_dir ?? "—"}</span>
          </div>
          <div className="stat-row">
            <span className="label">数据目录</span>
            <span className="value small">{meta?.data_dir ?? "—"}</span>
          </div>
        </div>
      </section>

      <section className="card prefs-section">
        <div className="settings-section-title">
          <div className="prefs-section-icon">
            <Info size={20} />
          </div>
          <div>
            <h2>关于 cat_catch</h2>
            <p>版本 {meta?.version ?? "1.0.0"}</p>
          </div>
        </div>
        <p className="desc about-text">
          cat_catch 是一个本地多平台视频下载工具：由yt-dlp + ffmpeg 驱动；内置的合并工具可把分离的音视频文件无损封装为 MP4。
          所有解析与下载都在本机完成，仅限个人学习与收藏使用，请尊重原作者版权与平台规则。
        </p>
      </section>
    </div>
  );
}
