import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import DockWidget from "./DockWidget";
import SetupWizard from "./SetupWizard";
import "./index.css";

const view = new URLSearchParams(window.location.search).get("view");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {view === "setup" ? (
      <SetupWizard />
    ) : view === "dock" ? (
      <DockWidget />
    ) : (
      <App />
    )}
  </React.StrictMode>
);
