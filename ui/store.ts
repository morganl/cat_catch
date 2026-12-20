import { create } from "zustand";
import { api } from "./bridge";
import { ACTIVE_STATUSES, activeJob, type AppMeta, type HistoryItem, type JobEvent, type Prefs, type ResolvedCard } from "./model";

export type ViewKey = "download" | "tasks" | "merge" | "prefs";

export interface Toast {
  id: number;
  text: string;
  kind: "info" | "ok" | "err";
}

interface AppState {
  ready: boolean;
  view: ViewKey;
  prefs: Prefs;
  meta: AppMeta | null;
  mode: "video" | "audio";
  inputText: string;
  resolving: boolean;
  cards: ResolvedCard[];
  jobs: Record<string, JobEvent>;
  history: HistoryItem[];
  toasts: Toast[];
  boot: () => Promise<void>;
  setView: (view: ViewKey) => void;
  toast: (text: string, kind?: Toast["kind"]) => void;
  dropToast: (id: number) => void;
  setInputText: (v: string) => void;
  setMode: (m: "video" | "audio") => void;
  resolveInput: () => Promise<void>;
  removeCard: (uid: string) => void;
  setCardFormat: (uid: string, formatId: string) => void;
  startDownload: (card: ResolvedCard) => Promise<void>;
  startAll: () => Promise<void>;
  cancelJob: (jobId: string) => Promise<void>;
  refreshHistory: () => Promise<void>;
  clearHistory: () => Promise<void>;
  removeHistory: (id: string) => Promise<void>;
  savePrefs: (patch: Partial<Prefs>, quiet?: boolean) => Promise<void>;
}

const defaultPrefs: Prefs = {
  save_dir: "",
  prefer_h264: true,
  default_quality: "best",
  cookies_file: "",
  use_edge_cookies: false,
};

let toastSeq = 0;
let cardSeq = 0;
let bootPromise: Promise<void> | null = null;

function message(err: unknown): string {
  return typeof err === "string" ? err : err instanceof Error ? err.message : "操作失败";
}

export function parseLinks(text: string): string[] {
  const matches = text.match(/https?:\/\/[^\s"'<>，。！？、；：）】》」』]+/g) ?? [];
  const seen = new Set<string>();
  const out: string[] = [];
  for (const raw of matches) {
    const url = raw.replace(/[),.;!?]+$/g, "");
    if (!url || seen.has(url)) continue;
    seen.add(url);
    out.push(url);
  }
  return out;
}

export const useStore = create<AppState>((set, get) => ({
  ready: false,
  view: "download",
  prefs: defaultPrefs,
  meta: null,
  mode: "video",
  inputText: "",
  resolving: false,
  cards: [],
  jobs: {},
  history: [],
  toasts: [],

  boot: () => {
    if (bootPromise) return bootPromise;
    bootPromise = (async () => {
      try {
        void api.onJobUpdate((ev) => {
          set((s) => ({ jobs: { ...s.jobs, [ev.job_id]: ev } }));
          if (ev.status === "done") {
            get().toast(`下载完成：${ev.title.slice(0, 26)}`, "ok");
            void get().refreshHistory();
          } else if (ev.status === "error") {
            get().toast(`下载失败：${ev.message ?? ev.title}`, "err");
            void get().refreshHistory();
          }
        });
        const [meta, prefs, history] = await Promise.all([api.appMeta(), api.prefsLoad(), api.historyLoad()]);
        set({ prefs: { ...defaultPrefs, ...prefs }, meta, history, ready: true });
      } catch (err) {
        set({ ready: true });
        get().toast(`启动加载失败：${message(err)}`, "err");
      }
    })();
    return bootPromise;
  },

  setView: (view) => set({ view }),

  toast: (text, kind = "info") => {
    const id = ++toastSeq;
    set((s) => ({ toasts: [...s.toasts.slice(-3), { id, text, kind }] }));
    setTimeout(() => get().dropToast(id), 4200);
  },

  dropToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),

  setInputText: (inputText) => set({ inputText }),
  setMode: (mode) => set({ mode }),

  resolveInput: async () => {
    const { inputText, resolving, prefs } = get();
    if (resolving) return;
    const urls = parseLinks(inputText);
    if (urls.length === 0) {
      get().toast("没有识别到链接，请粘贴视频分享链接", "err");
      return;
    }
    set({ resolving: true });
    try {
      const results = await api.resolveLinks(urls);
      const newCards: ResolvedCard[] = results.map((r) => {
        let formatId = "";
        if (r.item && prefs.default_quality !== "best") {
          const want = `${prefs.default_quality}P`;
          const hit = r.item.formats.find((f) => f.label === want);
          if (hit) formatId = hit.id;
        }
        return { uid: `c${++cardSeq}`, url: r.url, ok: r.ok, item: r.item, error: r.error, formatId };
      });
      set((s) => ({ cards: [...newCards, ...s.cards], inputText: "" }));
      const okCount = newCards.filter((c) => c.ok).length;
      const failCount = newCards.length - okCount;
      if (failCount === 0) get().toast(`已解析 ${okCount} 个链接`, "ok");
      else if (okCount === 0) get().toast(`解析失败：${newCards[0]?.error ?? "未知错误"}`, "err");
      else get().toast(`解析完成：成功 ${okCount} 个，失败 ${failCount} 个`, "info");
    } catch (err) {
      get().toast(`解析失败：${message(err)}`, "err");
    } finally {
      set({ resolving: false });
    }
  },

  removeCard: (uid) => set((s) => ({ cards: s.cards.filter((c) => c.uid !== uid) })),

  setCardFormat: (uid, formatId) =>
    set((s) => ({ cards: s.cards.map((c) => (c.uid === uid ? { ...c, formatId } : c)) })),

  startDownload: async (card) => {
    if (!card.item) return;
    const { mode } = get();
    try {
      const ev = await api.downloadStart({
        item: card.item,
        mode,
        format_id: mode === "audio" ? null : card.formatId || null,
        quality_label: mode === "audio" ? "MP3" : null,
      });
      set((s) => ({
        jobs: { ...s.jobs, [ev.job_id]: ev },
        cards: s.cards.map((c) => (c.uid === card.uid ? { ...c, jobId: ev.job_id } : c)),
      }));
      get().toast(`已加入任务：${card.item.title.slice(0, 24)}`, "ok");
    } catch (err) {
      get().toast(`启动下载失败：${message(err)}`, "err");
    }
  },

  startAll: async () => {
    const { cards, jobs } = get();
    const targets = cards.filter((c) => c.ok && c.item && !activeJob(c, jobs));
    if (targets.length === 0) return;
    for (const card of targets) {
      await get().startDownload(card);
    }
  },

  cancelJob: async (jobId) => {
    try {
      await api.cancelJob(jobId);
    } catch (err) {
      get().toast(`取消失败：${message(err)}`, "err");
    }
  },

  refreshHistory: async () => {
    try {
      const history = await api.historyLoad();
      set({ history });
    } catch {
      /* 忽略刷新失败 */
    }
  },

  clearHistory: async () => {
    try {
      await api.historyClear();
      set({ history: [] });
      get().toast("下载记录已清空", "ok");
    } catch (err) {
      get().toast(`清空失败：${message(err)}`, "err");
    }
  },

  removeHistory: async (id) => {
    try {
      await api.historyRemove(id);
      set((s) => ({ history: s.history.filter((h) => h.id !== id) }));
    } catch (err) {
      get().toast(`删除失败：${message(err)}`, "err");
    }
  },

  savePrefs: async (patch, quiet) => {
    const next = { ...get().prefs, ...patch };
    try {
      const saved = await api.prefsSave(next);
      set({ prefs: { ...defaultPrefs, ...saved } });
      if (!quiet) get().toast("设置已保存", "ok");
    } catch (err) {
      get().toast(`保存设置失败：${message(err)}`, "err");
    }
  },
}));

export function hasActiveJobs(jobs: Record<string, JobEvent>): boolean {
  return Object.values(jobs).some((j) => ACTIVE_STATUSES.includes(j.status));
}
