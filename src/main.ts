import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { store } from "./lib/state.svelte";

store.init().catch((e) => console.error("init failed", e));

const app = mount(App, { target: document.getElementById("app")! });
export default app;
