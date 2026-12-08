import { createApp } from "vue";
import "@fontsource-variable/inter";
import "./style.css";
import App from "./App.vue";
import Indicator from "./Indicator.vue";

const params = new URLSearchParams(location.search);
const view = params.get("view");
const mock = import.meta.env.DEV ? params.get("mock") : null;

async function start() {
  if (mock) {
    // dev only (see src/dev/mock.ts) - removed from production builds
    const m = await import("./dev/mock");
    m.installMock(mock);
    createApp(App).mount("#app");
    m.applyScenario(mock);
    return;
  }
  createApp(view === "indicator" ? Indicator : App).mount("#app");
}
start();
