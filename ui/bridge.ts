import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppMeta,
  HistoryItem,
  JobEvent,
  MediaItem,
  MergeResult,
  Prefs,
  ProbeFile,
  ResolveResult,
} from "./model";

export interface DownloadRequestPayload {
  item: MediaItem;
  mode: "video" | "audio";
  format_id: string | null;
  quality_label: string | null;
}

export const api = {
  appMeta: () => invoke<AppMeta>("app_meta"),
  prefsLoad: () => invoke<Prefs>("prefs_load"),
  prefsSave: (prefs: Prefs) => invoke<Prefs>("prefs_save", { prefs }),
  resolveLinks: (urls: string[]) => invoke<ResolveResult[]>("resolve_links", { urls }),
  downloadStart: (req: DownloadRequestPayload) => invoke<JobEvent>("download_start", { req }),
  cancelJob: (jobId: string) => invoke<void>("cancel_job", { jobId }),
  historyLoad: () => invoke<HistoryItem[]>("history_load"),
  historyClear: () => invoke<void>("history_clear"),
  historyRemove: (id: string) => invoke<void>("history_remove", { id }),
  probeFiles: (paths: string[]) => invoke<ProbeFile[]>("probe_files", { paths }),
  mergeFiles: (paths: string[]) => invoke<MergeResult>("merge_files", { paths }),
  openPath: (path: string) => invoke<void>("open_path", { path }),
  clipboardRead: () => invoke<string>("clipboard_read"),
  fetchThumb: (url: string, referer: string | null) => invoke<string>("fetch_thumb", { url, referer }),
  onJobUpdate: (cb: (ev: JobEvent) => void): Promise<UnlistenFn> =>
    listen<JobEvent>("job_update", (e) => cb(e.payload)),
};
