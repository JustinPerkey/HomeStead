import { useState } from "react";

import { artifacts as artifactApi, errorMessage } from "./api";
import { AssistantPanel } from "./panels/AssistantPanel";
import { PlanPanel } from "./panels/PlanPanel";
import { ProjectsPanel } from "./panels/ProjectsPanel";
import { TasksPanel } from "./panels/TasksPanel";
import { ToolsPanel } from "./panels/ToolsPanel";
import "./App.css";

const TABS = [
  { id: "plan", label: "Plan" },
  { id: "projects", label: "Projects" },
  { id: "assistant", label: "Assistant" },
  { id: "tasks", label: "Tasks" },
  { id: "tools", label: "Tools" },
] as const;

type Tab = (typeof TABS)[number]["id"];

function App() {
  const [tab, setTab] = useState<Tab>("plan");
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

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

  return (
    <main className="app">
      <header className="app__header">
        <h1>HomeStead</h1>
        <nav className="tabs">
          {TABS.map((entry) => (
            <button
              key={entry.id}
              className={tab === entry.id ? "tab tab--active" : "tab"}
              onClick={() => setTab(entry.id)}
            >
              {entry.label}
            </button>
          ))}
        </nav>
        <button className="ghost" onClick={() => void exportArtifacts()}>
          Export markdown
        </button>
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

      {tab === "plan" && <PlanPanel onError={setError} />}
      {tab === "projects" && <ProjectsPanel onError={setError} />}
      {tab === "assistant" && <AssistantPanel onError={setError} />}
      {tab === "tasks" && <TasksPanel onError={setError} />}
      {tab === "tools" && <ToolsPanel onError={setError} />}
    </main>
  );
}

export default App;
