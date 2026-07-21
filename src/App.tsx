import { useCallback, useEffect, useState } from "react";

import { artifacts as artifactApi, bundles as bundleApi, errorMessage } from "./api";
import { AssistantPanel } from "./panels/AssistantPanel";
import { DashboardPanel } from "./panels/DashboardPanel";
import { PlanPanel } from "./panels/PlanPanel";
import { ProjectsPanel } from "./panels/ProjectsPanel";
import { TasksPanel } from "./panels/TasksPanel";
import { ToolsPanel } from "./panels/ToolsPanel";
import { WorkSessionView } from "./panels/WorkSessionView";
import { Icon } from "./icons";
import "./App.css";

const TABS = [
  { id: "dashboard", label: "Dashboard", title: "Dashboard", sub: "What the house needs next" },
  { id: "plan", label: "Plan", title: "Plan", sub: "Batch work while the access is open" },
  { id: "projects", label: "Projects", title: "Projects", sub: "Organized by room" },
  { id: "assistant", label: "Assistant", title: "Assistant", sub: "Describe a job, get a task bundle" },
  { id: "tasks", label: "Tasks", title: "Tasks", sub: "Everything outstanding" },
  { id: "tools", label: "Tools", title: "Tools", sub: "What you own and where it lives" },
] as const;

export type Tab = (typeof TABS)[number]["id"];

type Theme = "dark" | "light";

const THEME_KEY = "homestead.theme";

function App() {
  const [tab, setTab] = useState<Tab>("dashboard");
  const [theme, setTheme] = useState<Theme>(
    () => (localStorage.getItem(THEME_KEY) as Theme | null) ?? "dark",
  );
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [readyBundles, setReadyBundles] = useState(0);
  // A session is a window over the whole app, not a panel: it's what you have
  // open while your hands are dirty, whichever tab you started from.
  const [sessionIds, setSessionIds] = useState<number[] | null>(null);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    localStorage.setItem(THEME_KEY, theme);
  }, [theme]);

  // Panels load once on mount, so finishing work in a session would leave them
  // stale. Bumping this remounts whichever one is showing.
  const [version, setVersion] = useState(0);

  // The nav badge counts bundles with open work. Re-read on every tab change,
  // since assigning or completing a task anywhere can move it.
  useEffect(() => {
    bundleApi
      .plan()
      .then((plans) => setReadyBundles(plans.length))
      .catch(() => setReadyBundles(0));
  }, [tab, version]);

  const goPlan = useCallback(() => setTab("plan"), []);
  const refreshPanels = useCallback(async () => {
    setVersion((n) => n + 1);
  }, []);

  async function exportArtifacts() {
    try {
      const result = await artifactApi.export();
      setError(null);
      setNotice(`Wrote ${result.projectPaths.length + 1} file(s) to ${result.directory}`);
    } catch (err) {
      setNotice(null);
      setError(errorMessage(err));
    }
  }

  const current = TABS.find((entry) => entry.id === tab) ?? TABS[0];

  return (
    <div className="shell">
      <aside className="side">
        <div className="side__brand">
          <div className="side__mark">H</div>
          <div>
            <div className="side__name">HOMESTEAD</div>
            <div className="side__tag">HOME · OPS</div>
          </div>
        </div>

        <nav className="nav">
          {TABS.map((entry) => (
            <button
              key={entry.id}
              className={tab === entry.id ? "nav__item is-active" : "nav__item"}
              onClick={() => setTab(entry.id)}
              aria-current={tab === entry.id ? "page" : undefined}
            >
              <Icon name={entry.id} />
              <span>{entry.label}</span>
              {entry.id === "plan" && readyBundles > 0 && (
                <span className="nav__count">{readyBundles}</span>
              )}
            </button>
          ))}
        </nav>

        <div className="side__foot">
          <div className="storage">
            <div className="storage__label">STORAGE</div>
            <div className="storage__file">homestead.sqlite3</div>
            <div className="storage__state">
              <span className="storage__dot" />
              local · offline
            </div>
          </div>
          <div className="themes">
            <button
              className={theme === "dark" ? "is-active" : undefined}
              onClick={() => setTheme("dark")}
            >
              ◐ Dark
            </button>
            <button
              className={theme === "light" ? "is-active" : undefined}
              onClick={() => setTheme("light")}
            >
              ☀ Light
            </button>
          </div>
        </div>
      </aside>

      <main className="main">
        <header className="topbar">
          <div>
            <h1 className="topbar__title">{current.title}</h1>
            <div className="topbar__sub">{current.sub}</div>
          </div>
          <div className="topbar__actions">
            <button className="ghost" onClick={() => void exportArtifacts()}>
              Export markdown
            </button>
          </div>
        </header>

        {error && (
          <div className="banner banner--error" role="alert">
            {error}
            <button className="banner__dismiss" onClick={() => setError(null)}>
              ×
            </button>
          </div>
        )}

        {notice && (
          <div className="banner" role="status">
            {notice}
            <button className="banner__dismiss" onClick={() => setNotice(null)}>
              ×
            </button>
          </div>
        )}

        <div className="content" key={version}>
          {tab === "dashboard" && (
            <DashboardPanel
              onError={setError}
              onOpenPlan={goPlan}
              onStartSession={setSessionIds}
            />
          )}
          {tab === "plan" && <PlanPanel onError={setError} onStartSession={setSessionIds} />}
          {tab === "projects" && (
            <ProjectsPanel onError={setError} onStartSession={setSessionIds} />
          )}
          {tab === "assistant" && <AssistantPanel onError={setError} />}
          {tab === "tasks" && <TasksPanel onError={setError} onStartSession={setSessionIds} />}
          {tab === "tools" && <ToolsPanel onError={setError} />}
        </div>
      </main>

      {sessionIds && (
        <WorkSessionView
          taskIds={sessionIds}
          onClose={() => setSessionIds(null)}
          onError={setError}
          onChange={refreshPanels}
        />
      )}
    </div>
  );
}

export default App;
