import { Combine, Download, ListTodo, Settings2 } from "lucide-react";
import { ACTIVE_STATUSES } from "../model";
import { useStore, type ViewKey } from "../store";
import Logo from "./Logo";

const ITEMS: { key: ViewKey; label: string; icon: typeof Download }[] = [
  { key: "download", label: "下载", icon: Download },
  { key: "tasks", label: "下载任务", icon: ListTodo },
  { key: "merge", label: "合并工具", icon: Combine },
  { key: "prefs", label: "设置", icon: Settings2 },
];

export default function Rail() {
  const view = useStore((s) => s.view);
  const setView = useStore((s) => s.setView);
  const meta = useStore((s) => s.meta);
  const activeCount = useStore((s) => Object.values(s.jobs).filter((j) => ACTIVE_STATUSES.includes(j.status)).length);

  return (
    <nav className="rail" aria-label="主导航">
      <div className="rail-heading">
        <span>猫抓下载</span>
        <small>多平台视频下载器</small>
      </div>
      <div className="rail-label">工作台</div>
      {ITEMS.map(({ key, label, icon: Icon }) => (
        <button
          key={key}
          className={`rail-item${view === key ? " active" : ""}`}
          aria-current={view === key ? "page" : undefined}
          onClick={() => setView(key)}
        >
          <Icon size={17} strokeWidth={1.8} />
          {label}
          {key === "tasks" && activeCount > 0 && <span className="rail-badge">{activeCount}</span>}
        </button>
      ))}
      <div className="rail-foot">
        <span className="rail-logo">
          <Logo size={26} />
        </span>
        <span>
          v{meta?.version ?? "0.1.0"}
          <br />© sjjws
        </span>
      </div>
    </nav>
  );
}
