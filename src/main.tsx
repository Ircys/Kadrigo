import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./style.css";

// The browser inside the window would load the page again in the middle of the work, or print it.
addEventListener("keydown", (e) => {
  if (e.key === "F5" || (e.ctrlKey && ["r", "p"].includes(e.key.toLowerCase()))) e.preventDefault();
});

createRoot(document.getElementById("root")!).render(<App />);
