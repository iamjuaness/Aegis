// Page for the README recording: Aegis with a fake backend. Use `/demo.html?step=...`.
import { emit, install } from "./mock";

const q = new URLSearchParams(location.search);
const step = q.get("step") ?? "dashboard";
install({ theme: q.get("theme") ?? "dark", lang: q.get("lang") ?? "en" });

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const click = (match: (b: HTMLButtonElement) => boolean) => [...document.querySelectorAll<HTMLButtonElement>("button")].find(match)?.click();

await import("/src/main.tsx");
const { useStore } = await import("/src/store.ts");
while (!useStore.getState().info) await sleep(50);
await sleep(300);

const metrics = (ms: number, f: number) => ({ files: f, dirs: Math.round(f / 5.5), skipped: 6687, errors: 0, logical_bytes: 404e9 * (f / 3.0e6), allocated_bytes: 408e9 * (f / 3.0e6), elapsed_ms: ms, entries_per_sec: Math.round(f / (ms / 1000)) });
const done = { id: 1, status: "Completed", data: { metrics: metrics(7900, 3004370) } };
const set = useStore.setState;

if (step === "scanning") set({ view: "scan", scanning: true, scanRoot: "C:\\", progress: metrics(4300, 1_920_000), result: null });
if (step === "scanned") set({ view: "scan", scanning: false, scanRoot: "C:\\", progress: metrics(7900, 3004370), result: done });
if (["recs", "plan", "done"].includes(step)) set({ view: "recommendations", result: done });
if (step === "tools") set({ view: "tools" });
if (step === "insights") set({ view: "insights" });
if (step === "plan" || step === "done") {
  await sleep(500);
  click((b) => b.classList.contains("primary") && b.closest(".actionbar") !== null);
  await sleep(500);
}
if (step === "done") {
  const run = [...(document.querySelector("table.plan")?.parentElement?.querySelectorAll("button") ?? [])].find((b) => !b.disabled);
  run?.click();
  await sleep(2500);
}
void emit;
document.title = "ready";
