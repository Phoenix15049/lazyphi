import { createApp } from "vue";
import "@fontsource-variable/inter";
import "./style.css";
import App from "./App.vue";
import Indicator from "./Indicator.vue";

const view = new URLSearchParams(location.search).get("view");
createApp(view === "indicator" ? Indicator : App).mount("#app");
