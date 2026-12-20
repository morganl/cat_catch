export const ACTIVE_STATUSES = ["queued", "downloading", "merging", "resolving"];

export interface FormatOption {
  id: string;
  label: string;
  height: number | null;
}

export interface MediaItem {
  key: string;
  platform: string;
  platform_name: string;
  title: string;
  author: string;
  cover: string;
  duration: number | null;
  page_url: string;
  formats: FormatOption[];
  direct_urls: string[];
  filesize: number | null;
}

export interface ResolveResult {
  url: string;
  ok: boolean;
  item: MediaItem | null;
  error: string | null;
}

export interface ResolvedCard {
  uid: string;
  url: string;
  ok: boolean;
  item: MediaItem | null;
  error: string | null;
  formatId: string;
  jobId?: string;
}

export interface Prefs {
  save_dir: string;
  prefer_h264: boolean;
  default_quality: string;
  cookies_file: string;
  use_edge_cookies: boolean;
}

export interface AppMeta {
  version: string;
  data_dir: string;
  default_save_dir: string;
  bin_dir: string;
  ytdlp_version: string;
  ffmpeg_version: string;
  edge_path: string;
}

export interface JobEvent {
  job_id: string;
  status: string;
  percent: number;
  downloaded: number;
  total: number;
  speed: number;
  eta: number | null;
  message: string | null;
  file: string | null;
  title: string;
  author: string;
  platform: string;
  platform_name: string;
  mode: string;
  quality: string;
}

export interface HistoryItem {
  id: string;
  title: string;
  author: string;
  platform: string;
  platform_name: string;
  mode: string;
  quality: string;
  file: string;
  size: number;
  at: string;
  status: string;
  error: string | null;
}

export interface ProbeFile {
  path: string;
  name: string;
  size: number;
  has_video: boolean;
  has_audio: boolean;
  is_media: boolean;
}

export interface MergeResult {
  output: string;
  size: number;
}

export function fmtDuration(sec: number | null | undefined): string {
  if (sec == null || !Number.isFinite(sec) || sec <= 0) return "--:--";
  const s = Math.round(sec);
  const m = Math.floor(s / 60);
  const h = Math.floor(m / 60);
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m % 60)}:${pad(s % 60)}` : `${pad(m)}:${pad(s % 60)}`;
}

export function fmtBytes(n: number): string {
  if (!n || n <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let v = n;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

export function activeJob(card: ResolvedCard, jobs: Record<string, JobEvent>): JobEvent | null {
  if (!card.jobId) return null;
  const j = jobs[card.jobId];
  if (!j) return null;
  return ACTIVE_STATUSES.includes(j.status) ? j : null;
}

export function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}
