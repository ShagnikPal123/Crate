import { open } from "@tauri-apps/plugin-dialog";
import { api } from "./api";
import { store } from "./state.svelte";

export async function addFolder() {
  const dir = await open({ directory: true, multiple: true, title: "Add music folders" });
  if (!dir) return;
  for (const d of Array.isArray(dir) ? dir : [dir]) {
    try {
      await api.addFolder(d);
    } catch (e) {
      store.toast(String(e), "error");
    }
  }
  store.folders = await api.folders();
  store.toast("Scanning your music…");
}
