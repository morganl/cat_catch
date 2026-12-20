import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";
import Logo from "./Logo";

const win = getCurrentWindow();

export default function Frame() {
  return (
    <header className="frame" data-tauri-drag-region>
      <div className="brand" data-tauri-drag-region>
        <span className="brand-mark">
          <Logo size={24} />
        </span>
        <span className="wordmark" data-tauri-drag-region>
          cat_catch
        </span>
        <span className="tagline" data-tauri-drag-region>
          多平台视频下载工具
        </span>
      </div>
      <div className="winbtns">
        <button onClick={() => void win.minimize()} aria-label="最小化" title="最小化">
          <Minus size={15} />
        </button>
        <button onClick={() => void win.toggleMaximize()} aria-label="最大化" title="最大化 / 还原">
          <Square size={12} />
        </button>
        <button className="close" onClick={() => void win.close()} aria-label="关闭" title="关闭">
          <X size={15} />
        </button>
      </div>
    </header>
  );
}
