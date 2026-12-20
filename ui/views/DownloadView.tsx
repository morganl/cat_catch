import { useEffect, useRef } from "react";
import {
  AlertCircle,
  CheckCircle2,
  ClipboardPaste,
  Download,
  Film,
  FolderOpen,
  Link2,
  Loader2,
  Music2,
  Sparkles,
  X,
} from "lucide-react";
import { api } from "../bridge";
import { activeJob, baseName, fmtBytes, fmtDuration, type ResolvedCard } from "../model";
import Logo from "../parts/Logo";
import Thumb from "../parts/Thumb";
import { useStore } from "../store";

export default function DownloadView() {
  const mode = useStore((s) => s.mode);
  const setMode = useStore((s) => s.setMode);
  const inputText = useStore((s) => s.inputText);
  const setInputText = useStore((s) => s.setInputText);
  const resolving = useStore((s) => s.resolving);
  const resolveInput = useStore((s) => s.resolveInput);
  const cards = useStore((s) => s.cards);
  const jobs = useStore((s) => s.jobs);
  const toast = useStore((s) => s.toast);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    textareaRef.current?.focus();
  }, []);

  const paste = async () => {
    try {
      const text = await api.clipboardRead();
      if (!text.trim()) {
        toast("剪贴板是空的", "info");
        return;
      }
      setInputText(inputText ? `${inputText}\n${text}` : text);
      textareaRef.current?.focus();
    } catch {
      toast("读取剪贴板失败", "err");
    }
  };

  const okCards = cards.filter((c) => c.ok && c.item);
  const canStartAll = okCards.some((c) => !activeJob(c, jobs));

  return (
    <div className="stack">
      <div className="view-head">
        <div>
          <span className="eyebrow">CAT CATCH · 在线解析</span>
          <h1>视频下载</h1>
          <p className="sub">粘贴抖音、哔哩哔哩等平台的分享链接，解析后一键保存到本地</p>
        </div>
      </div>

      <section className="welcome-card">
        <div className="hero-orbit hero-orbit-a" />
        <div className="hero-orbit hero-orbit-b" />
        <div className="welcome-copy">
          <div className="welcome-label">
            <Sparkles size={13} /> 多平台 · 原画保存 · 自动合并 MP4
          </div>
          <h2>把喜欢的视频，稳稳收进本地</h2>
          <p>
            支持抖音等1000+主流国内外视频平台，复制视频链接，也支持分享链接
          </p>
        </div>
        <div className="welcome-art">
          <Logo size={92} />
        </div>
      </section>

      <section className="card compose-card">
        <div className="row wrap compose-head">
          <div className="grow">
            <label className="field-label" htmlFor="link-input">
              视频链接
            </label>
            <span className="desc">一行一个，或直接粘贴 App 分享出来的整段文字</span>
          </div>
          <div className="segmented" role="tablist" aria-label="下载类型">
            <button
              className={mode === "video" ? "active" : ""}
              onClick={() => setMode("video")}
              role="tab"
              aria-selected={mode === "video"}
            >
              <Film size={14} /> 视频 MP4
            </button>
            <button
              className={mode === "audio" ? "active" : ""}
              onClick={() => setMode("audio")}
              role="tab"
              aria-selected={mode === "audio"}
            >
              <Music2 size={14} /> 音频 MP3
            </button>
          </div>
        </div>
        <textarea
          id="link-input"
          ref={textareaRef}
          className="textarea link-input"
          placeholder={
            "例如：\n8.46 复制打开抖音，看看【xxx的作品】… https://v.douyin.com/xxxxxxx/\nhttps://www.bilibili.com/video/BV1xx411c7mD"
          }
          value={inputText}
          onChange={(e) => setInputText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
              e.preventDefault();
              void resolveInput();
            }
          }}
        />
        <div className="row wrap compose-actions">
          <button className="btn btn-ghost" onClick={() => void paste()}>
            <ClipboardPaste size={16} /> 粘贴剪贴板
          </button>
          {inputText && (
            <button className="btn btn-ghost" onClick={() => setInputText("")}>
              <X size={15} /> 清空
            </button>
          )}
          <div className="grow" />
          <span className="keyboard-hint">
            <kbd>Ctrl</kbd>+<kbd>Enter</kbd> 快速解析
          </span>
          <button
            className="btn btn-primary btn-lg"
            onClick={() => void resolveInput()}
            disabled={resolving || !inputText.trim()}
          >
            {resolving ? <Loader2 size={17} className="spin" /> : <Link2 size={17} />}
            {resolving ? "解析中…" : "解析链接"}
          </button>
        </div>
      </section>

      {cards.length > 0 && (
        <section className="stack results">
          <div className="row results-head">
            <div className="grow">
              <h2 className="section-title">解析结果</h2>
              <span className="muted">
                共 {cards.length} 条 · 成功 {okCards.length} 条
              </span>
            </div>
            <button
              className="btn btn-primary"
              disabled={!canStartAll}
              onClick={() => void useStore.getState().startAll()}
            >
              <Download size={16} /> 全部下载{mode === "audio" ? "（MP3）" : ""}
            </button>
          </div>
          <div className="item-list">
            {cards.map((card) => (
              <ItemCard key={card.uid} card={card} />
            ))}
          </div>
        </section>
      )}

      {cards.length === 0 && !resolving && (
        <div className="empty card">
          <div className="empty-icon">
            <Logo size={40} />
          </div>
          <strong>还没有解析结果</strong>
          <span className="muted">把分享链接粘贴到上面，点击「解析链接」开始</span>
        </div>
      )}
    </div>
  );
}

function ItemCard({ card }: { card: ResolvedCard }) {
  const jobs = useStore((s) => s.jobs);
  const mode = useStore((s) => s.mode);
  const prefs = useStore((s) => s.prefs);
  const setCardFormat = useStore((s) => s.setCardFormat);
  const removeCard = useStore((s) => s.removeCard);
  const startDownload = useStore((s) => s.startDownload);
  const cancelJob = useStore((s) => s.cancelJob);
  const toast = useStore((s) => s.toast);

  if (!card.ok || !card.item) {
    return (
      <article className="card item-card item-error">
        <div className="item-cover item-cover-empty">
          <AlertCircle size={26} />
        </div>
        <div className="item-body">
          <div className="row wrap">
            <span className="chip chip-err">解析失败</span>
            <span className="item-url">{card.url}</span>
          </div>
          <p className="item-desc">{card.error ?? "未知错误"}</p>
        </div>
        <div className="item-side">
          <button className="btn-icon danger" title="移除" onClick={() => removeCard(card.uid)}>
            <X size={16} />
          </button>
        </div>
      </article>
    );
  }

  const item = card.item;
  const active = activeJob(card, jobs);
  const job = card.jobId ? jobs[card.jobId] : undefined;
  const referer = item.platform === "douyin" ? "https://www.douyin.com/" : item.page_url;

  const openFile = async () => {
    if (!job?.file) return;
    try {
      await api.openPath(job.file);
    } catch (err) {
      toast(typeof err === "string" ? err : "打开失败", "err");
    }
  };

  return (
    <article className="card item-card">
      <div className="item-cover">
        <Thumb url={item.cover} referer={referer} alt="" />
      </div>
      <div className="item-body">
        <div className="row wrap item-tags">
          <span className="chip">{item.platform_name}</span>
          {item.author && <span className="item-author">{item.author}</span>}
          <span className="item-dot">·</span>
          <span className="muted">{fmtDuration(item.duration)}</span>
          {item.formats.length > 0 && <span className="chip chip-muted">{item.formats[0].label} 可选</span>}
        </div>
        <h3 className="item-title" title={item.title}>
          {item.title}
        </h3>

        {active ? (
          <div className="item-progress">
            <div className="bar-track">
              <div
                className="bar-fill"
                style={{ width: `${Math.max(2, Math.min(100, active.percent))}%` }}
              />
            </div>
            <div className="row wrap progress-meta">
              <span>{active.status === "queued" ? "排队中…" : `${active.percent.toFixed(0)}%`}</span>
              {active.downloaded > 0 && (
                <span>
                  {fmtBytes(active.downloaded)}
                  {active.total > 0 ? ` / ${fmtBytes(active.total)}` : ""}
                </span>
              )}
              {active.speed > 0 && <span>{fmtBytes(active.speed)}/s</span>}
              {active.eta != null && active.eta > 0 && <span>剩余 {Math.ceil(active.eta)} 秒</span>}
            </div>
          </div>
        ) : job?.status === "done" ? (
          <div className="item-done">
            <CheckCircle2 size={15} /> 已保存：{job.file ? baseName(job.file) : item.title}
          </div>
        ) : job?.status === "error" ? (
          <div className="item-fail">
            <AlertCircle size={15} /> 上次失败：{job.message ?? "下载失败"}
          </div>
        ) : job?.status === "canceled" ? (
          <div className="muted">已取消</div>
        ) : null}

        {mode === "video" && item.formats.length > 0 && (
          <div className="row item-options">
            <label className="option-label" htmlFor={`fmt-${card.uid}`}>
              画质
            </label>
            <select
              id={`fmt-${card.uid}`}
              className="select select-sm"
              value={card.formatId}
              onChange={(e) => setCardFormat(card.uid, e.target.value)}
              disabled={!!active}
            >
              <option value="">最高画质{prefs.prefer_h264 ? "（优先 H.264）" : ""}</option>
              {item.formats.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.label}
                </option>
              ))}
            </select>
          </div>
        )}
      </div>
      <div className="item-side">
        <button
          className="btn-icon danger"
          title="移除"
          onClick={() => removeCard(card.uid)}
          disabled={!!active}
        >
          <X size={16} />
        </button>
        {job?.status === "done" && job.file ? (
          <button className="btn btn-soft" onClick={() => void openFile()}>
            <FolderOpen size={15} /> 打开
          </button>
        ) : active ? (
          <button className="btn btn-danger" onClick={() => void cancelJob(active.job_id)}>
            <X size={15} /> 取消
          </button>
        ) : (
          <button className="btn btn-primary" onClick={() => void startDownload(card)}>
            {mode === "audio" ? <Music2 size={15} /> : <Download size={15} />}
            {job?.status === "error" || job?.status === "canceled" ? "重试" : "下载"}
          </button>
        )}
      </div>
    </article>
  );
}
