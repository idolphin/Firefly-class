import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@chinese-fonts/yozai/dist/Yozai-Regular/result.css";
import "@chinese-fonts/yozai/dist/Yozai-Bold/result.css";
import "lxgw-wenkai-lite-webfont/lxgwwenkailite-regular.css";
import "lxgw-wenkai-lite-webfont/lxgwwenkailite-bold.css";
import App from "./App";
import "./index.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
