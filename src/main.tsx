import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { installWebDemoIfBrowser } from "./direct/webDemo";
import "./styles/tokens.css";
import "./direct/reading.css";

window.EXCALIDRAW_ASSET_PATH = "/excalidraw-assets/";
installWebDemoIfBrowser();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
