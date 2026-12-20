import { useEffect, useRef } from "react";
import Frame from "./parts/Frame";
import Logo from "./parts/Logo";
import Rail from "./parts/Rail";
import Toasts from "./parts/Toasts";
import { useStore } from "./store";
import DownloadView from "./views/DownloadView";
import MergeView from "./views/MergeView";
import PrefsView from "./views/PrefsView";
import TasksView from "./views/TasksView";

export default function Shell() {
  const ready = useStore((s) => s.ready);
  const view = useStore((s) => s.view);
  const stage = useRef<HTMLElement>(null);

  useEffect(() => {
    stage.current?.scrollTo({ top: 0 });
  }, [view]);

  useEffect(() => {
    void useStore.getState().boot();
  }, []);

  if (!ready) {
    return (
      <div className="boot">
        <span className="boot-mark"><Logo size={64} /></span>
        <p>正在准备 cat_catch…</p>
      </div>
    );
  }

  return (
    <div className="shell">
      <div className="backdrop" aria-hidden="true" />
      <Frame />
      <div className="body">
        <Rail />
        <main className="stage" ref={stage}>
          <div className="view-enter" key={view}>
            {view === "download" && <DownloadView />}
            {view === "tasks" && <TasksView />}
            {view === "merge" && <MergeView />}
            {view === "prefs" && <PrefsView />}
          </div>
        </main>
      </div>
      <Toasts />
    </div>
  );
}
