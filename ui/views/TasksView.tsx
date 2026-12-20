import { AlertCircle, CheckCircle2, FolderOpen, Loader2, Trash2, X } from "lucide-react";
import { api } from "../bridge";
import { baseName, fmtBytes, type HistoryItem } from "../model";
import { useStore } from "../store";

export default function TasksView() {
  const jobs = useStore((s) => s.jobs);
  const history = useStore((s) => s.history);
  const cancelJob = useStore((s) => s.cancelJob);
  const clearHistory = useStore((s) => s.clearHistory);
  const removeHistory = useStore((s) => s.removeHistory);
  const toast = useStore((s) => s.toast);

  const active = Object.values(jobs)
    .filter((j) => ["queued", "downloading", "merging", "resolving"].includes(j.status))
    .sort((a, b) => (a.job_id < b.job_id ? -1 : 1));

  const open = async (path: string) => {
    try {
      await api.openPath(path);
    } catch (err) {
      toast(typeof err === "string" ? err : "打开失败", "err");
    }
  };

  return (
    <div className="stack">
      <div className="view-head">
        <div>
          <span className="eyebrow">TASKS · 下载队列</span>
          <h1>下载任务</h1>
          <p className="sub">查看正在进行的下载与历史记录</p>
        </div>
      </div>

      <section className="card">
        <div className="row">
          <div className="grow">
            <h2>进行中</h2>
            <p className="card-sub">
              {active.length > 0 ? `${active.length} 个任务正在下载` : "当前没有进行中的任务"}
            </p>
          </div>
          {active.length > 0 && <Loader2 size={18} className="spin muted" />}
        </div>
        {active.length === 0 ? (
          <div className="empty compact">
            <span className="muted">回到「下载」页解析链接后，任务会出现在这里</span>
          </div>
        ) : (
          <div className="job-list">
            {active.map((j) => (
              <div key={j.job_id} className="job-card">
                <div className="row wrap job-head">
                  <span className="chip">{j.platform_name}</span>
                  <span className="chip chip-muted">{j.mode === "audio" ? "音频 MP3" : "视频 MP4"}</span>
                  {j.quality && <span className="chip chip-muted">{j.quality}</span>}
                  <span className="grow" />
                  <button className="btn btn-danger btn-sm" onClick={() => void cancelJob(j.job_id)}>
                    <X size={13} /> 取消
                  </button>
                </div>
                <div className="job-title" title={j.title}>
                  {j.author ? `${j.author} · ` : ""}
                  {j.title}
                </div>
                <div className="bar-track">
                  <div
                    className="bar-fill"
                    style={{ width: `${Math.max(2, Math.min(100, j.percent))}%` }}
                  />
                </div>
                <div className="row wrap progress-meta">
                  <span>{j.status === "queued" ? j.message ?? "排队中…" : `${j.percent.toFixed(0)}%`}</span>
                  {j.downloaded > 0 && (
                    <span>
                      {fmtBytes(j.downloaded)}
                      {j.total > 0 ? ` / ${fmtBytes(j.total)}` : ""}
                    </span>
                  )}
                  {j.speed > 0 && <span>{fmtBytes(j.speed)}/s</span>}
                  {j.eta != null && j.eta > 0 && <span>剩余 {Math.ceil(j.eta)} 秒</span>}
                  {j.message && j.status !== "queued" && j.percent <= 0 && <span>{j.message}</span>}
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="card">
        <div className="row">
          <div className="grow">
            <h2>下载记录</h2>
            <p className="card-sub">最近 {history.length} 条记录（最多保留 200 条）</p>
          </div>
          {history.length > 0 && (
            <button
              className="btn btn-ghost btn-sm"
              onClick={() => {
                if (window.confirm("确定清空全部下载记录吗？不会删除已下载的文件。")) {
                  void clearHistory();
                }
              }}
            >
              <Trash2 size={14} /> 清空记录
            </button>
          )}
        </div>
        {history.length === 0 ? (
          <div className="empty compact">
            <span className="muted">还没有下载记录</span>
          </div>
        ) : (
          <div className="history-list">
            {history.map((h) => (
              <HistoryRow
                key={h.id}
                item={h}
                onOpen={() => void open(h.file)}
                onRemove={() => void removeHistory(h.id)}
              />
            ))}
          </div>
        )}
      </section>
    </div>
  );
}

function HistoryRow({ item, onOpen, onRemove }: { item: HistoryItem; onOpen: () => void; onRemove: () => void }) {
  const ok = item.status === "done";
  return (
    <div className="history-row">
      <div className="history-main">
        <div className="row wrap">
          {ok ? (
            <span className="chip chip-ok">
              <CheckCircle2 size={12} /> 已完成
            </span>
          ) : (
            <span className="chip chip-err">
              <AlertCircle size={12} /> 失败
            </span>
          )}
          <span className="chip">{item.platform_name}</span>
          <span className="chip chip-muted">{item.mode === "audio" ? "MP3" : "MP4"}</span>
          <span className="muted">{item.quality}</span>
        </div>
        <div className="history-title" title={item.title}>
          {item.author ? `${item.author} · ` : ""}
          {item.title}
        </div>
        <div className="history-meta">
          <span>{item.at}</span>
          {ok && item.size > 0 && <span>{fmtBytes(item.size)}</span>}
          {ok && item.file && <span className="history-path" title={item.file}>{baseName(item.file)}</span>}
          {!ok && item.error && <span className="history-error">{item.error}</span>}
        </div>
      </div>
      <div className="row history-actions">
        {ok && item.file && (
          <button className="btn btn-soft btn-sm" onClick={onOpen}>
            <FolderOpen size={14} /> 打开所在文件夹
          </button>
        )}
        <button className="btn-icon danger" title="删除记录" onClick={onRemove}>
          <Trash2 size={15} />
        </button>
      </div>
    </div>
  );
}
