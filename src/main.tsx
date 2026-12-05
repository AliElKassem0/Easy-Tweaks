import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { inTauri } from "./api";
import { SummaryWindow } from "./components/SummaryWindow";

// The same page loads in every window. The game summary pops up in a second window named
// "summary" (lib.rs opens it): there, show the summary instead of the whole app.
// In the browser preview, /#summary does the same.
const isSummary = inTauri ? getCurrentWindow().label === "summary" : location.hash === "#summary";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{isSummary ? <SummaryWindow /> : <App />}</React.StrictMode>,
);
