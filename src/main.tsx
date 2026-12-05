import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Mini } from "./Mini";
import { api } from "./lib/api";
import "./index.css";

// One bundle, two windows: the full app, or the small timer that follows you around.
const Root = api.windowLabel() === "mini" ? Mini : App;

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Root />
  </StrictMode>,
);
