import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@philon-radar/ui/styles/tokens.css";
import { App } from "./App.js";

if (import.meta.env.DEV && typeof window !== "undefined") {
  const themeParam = new URLSearchParams(window.location.search).get("theme");
  if (themeParam === "light" || themeParam === "dark" || themeParam === "system") {
    document.documentElement.setAttribute("data-theme", themeParam);
  }
}

const root = document.getElementById("root");
if (!root) {
  throw new Error("Root element #root not found.");
}

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
