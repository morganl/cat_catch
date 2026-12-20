import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Combine,
  FileAudio,
  FileVideo,
  FolderOpen,
  FolderPlus,
  Loader2,
  Plus,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../bridge";
import { fmtBytes, type MergeResult, type ProbeFile } from "../model";
import { useStore } from "../store";

const MEDIA_EXTS = ["m4s", "mp4", "m4a", "mp3", "webm", "mkv", "flv", "ts", "mov", "aac", "wav", "ogg", "opus"];

export default function MergeView() {
  const toast = useStore((s) => s.toast);
  const [files, setFiles] = useState<ProbeFile[]>([]);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<MergeResult | null>(null);

  const addPaths = async (paths: string[]) => {
    if (paths.length === 0) return;
    try {
      const probed = await api.probeFiles(paths);
      setResult(null);
      setFiles((prev) => {
        const seen = new Set(prev.map((f) => f.path));
        const merged = [...prev];
        for (const f of probed) {
          if (!seen.has(f.path)) {
            seen.add(f.path);
            merged.push(f);
          }
        }
        return merged;
      });
      const media = probed.filter((f) => f.is_media).length;
      if (probed.length === 0) toast("没有找到可处理的媒体文件", "err");
      else if (media === 0) toast("所选文件中没有检测到音视频轨", "err");
    } catch (err) {
      toast(typeof err === "string" ? err : "读取文件失败", "err");
    }
  };

  const pickFiles = async () => {
    try {
      const picked = await open({
        multiple: true,
        filters: [{ name: "媒体文件", extensions: MEDIA_EXTS }],
      });
      const list = Array.isArray(picked) ? picked : picked ? [picked] : [];
      await addPaths(list);
    } catch (err) {
      toast(typeof err === "string" ? err : "打开文件选择器失败", "err");
    }
  };

  const pickFolder = async () => {
    try {
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked === "string") await addPaths([picked]);
    } catch (err) {
      toast(typeof err === "string" ? err : "打开文件夹选择器失败", "err");
    }
  };

  const runMerge = async () => {
    if (busy || files.length === 0) return;
    setBusy(true);
    setResult(null);
    try {
      const res = await api.mergeFiles(files.map((f) => f.path));
      setResult(res);
      toast("合并完成", "ok");
    } catch (err) {
      toast(typeof err === "string" ? err : "合并失败", "err");
    } finally {
      setBusy(false);
    }
  };

  const openResult = async () => {
    if (!result) return;
    try {
      await api.openPath(result.output);
    } catch (err) {
      toast(typeof err === "string" ? err : "打开失败", "err");
    }
  };

  const videoCount = files.filter((f) => f.has_video).length;
  const audioCount = files.filter((f) => f.has_audio && !f.has_video).length;

  return (
    <div className="stack">
      <div className="view-head">
        <div>
          <span className="eyebrow">MERGE · 本地工具</span>
          <h1>合并工具</h1>
          <p className="sub">把浏览器缓存或下载的音视频文件无损合并为一个 MP4，不重新编码</p>
        </div>
      </div>

      <section className="welcome-card merge-hero">
        <div className="hero-orbit hero-orbit-a" />
        <div className="welcome-copy">
          <div className="welcome-label">
            <Combine size={13} /> 自动识别音视频轨 · 无损封装
          </div>
          <h2>选中的音视频，合成一步到位</h2>
          <p>
            选择视频轨文件与纯音频轨文件，支持文件夹，输出到视频同目录下的
            <span className="mono"> 原文件名_合并.mp4</span>。只选一个文件时自动转封装为 MP4。
          </p>
        </div>
      </section>

      <section className="card">
        <div className="row wrap">
          <div className="grow">
            <h2>待处理文件</h2>
            <p className="card-sub">
              {files.length > 0
                ? `共 ${files.length} 个文件 · 视频轨 ${videoCount} 个 · 纯音频轨 ${audioCount} 个`
                : "支持 m4s / mp4 / m4a / mp3 / webm / mkv / flv / ts 等格式"}
            </p>
          </div>
          <div className="row wrap">
            <button className="btn btn-ghost" onClick={() => void pickFiles()}>
              <Plus size={15} /> 选择文件
            </button>
            <button className="btn btn-ghost" onClick={() => void pickFolder()}>
              <FolderPlus size={15} /> 选择文件夹
            </button>
            {files.length > 0 && (
              <button
                className="btn btn-ghost"
                onClick={() => {
                  setFiles([]);
                  setResult(null);
                }}
                disabled={busy}
              >
                <Trash2 size={15} /> 清空
              </button>
            )}
          </div>
        </div>

        {files.length === 0 ? (
          <div className="empty compact">
            <span className="muted">还没有选择文件，点击上方按钮添加要合并的音频或视频文件</span>
          </div>
        ) : (
          <div className="merge-list">
            {files.map((f) => (
              <div key={f.path} className="merge-row">
                <FileBadge file={f} />
                <div className="merge-main">
                  <div className="merge-name" title={f.path}>
                    {f.name}
                  </div>
                  <div className="merge-meta">
                    <span>{fmtBytes(f.size)}</span>
                    <span>{roleText(f)}</span>
                  </div>
                </div>
                <button
                  className="btn-icon danger"
                  title="移除"
                  disabled={busy}
                  onClick={() => setFiles((prev) => prev.filter((x) => x.path !== f.path))}
                >
                  <X size={16} />
                </button>
              </div>
            ))}
          </div>
        )}

        <div className="row wrap merge-actions">
          <div className="grow muted">
            {videoCount === 0 && files.length > 0 ? "至少需要一个包含视频轨的文件" : ""}
          </div>
          <button
            className="btn btn-primary btn-lg"
            disabled={busy || files.length === 0 || videoCount === 0}
            onClick={() => void runMerge()}
          >
            {busy ? <Loader2 size={17} className="spin" /> : <Combine size={17} />}
            {busy ? "合并中…" : "开始合并"}
          </button>
        </div>
      </section>

      {result && (
        <section className="card merge-result">
          <div className="row">
            <div className="prefs-section-icon">
              <Combine size={20} />
            </div>
            <div className="grow">
              <h2>合并完成</h2>
              <p className="card-sub">文件大小 {fmtBytes(result.size)}</p>
            </div>
            <button className="btn btn-primary" onClick={() => void openResult()}>
              <FolderOpen size={15} /> 打开所在文件夹
            </button>
          </div>
          <div className="prefs-path">{result.output}</div>
        </section>
      )}
    </div>
  );
}

function roleText(f: ProbeFile): string {
  if (f.has_video && f.has_audio) return "视频 + 音频（可直接转封装）";
  if (f.has_video) return "视频轨";
  if (f.has_audio) return "音频轨";
  return "未识别到音视频轨";
}

function FileBadge({ file }: { file: ProbeFile }) {
  if (file.has_video) {
    return (
      <span className="merge-badge merge-badge-video">
        <FileVideo size={18} />
      </span>
    );
  }
  if (file.has_audio) {
    return (
      <span className="merge-badge merge-badge-audio">
        <FileAudio size={18} />
      </span>
    );
  }
  return (
    <span className="merge-badge merge-badge-unknown">
      <X size={18} />
    </span>
  );
}
