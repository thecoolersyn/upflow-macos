import { createRoot } from "react-dom/client";
import "@fontsource-variable/sora/wght.css";
import "@fontsource-variable/jetbrains-mono/wght.css";
import "./styles.css";
import { isMac } from "./api";
import { App } from "./app";

document.documentElement.dataset.platform = isMac ? "macos" : "windows";
document.addEventListener("contextmenu", (event) => {
  if (isMac && event.target instanceof HTMLInputElement) return;
  event.preventDefault();
});

createRoot(document.getElementById("root")!).render(<App />);
