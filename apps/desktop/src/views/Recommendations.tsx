import { useCallback, useEffect, useState } from "react";
import { fmtBytes, fmtNum } from "../i18n";
import { CleanMethod, Evidence, Finding, ipc, Plan, Report, Safety } from "../ipc";
import { useStore, useT } from "../store";
import { plain } from "./Analyzer";
import { CleanupPanel } from "./CleanupPanel";

// Same limit as MIN_USEFUL_BYTES in aegis-application.
const MIN_USEFUL = 50 * 1024 * 1024;

const SAFETY_COLOR: Record<Safety, string> = {
  Safe: "#59a14f",
  Conditional: "#edc948",
  Review: "#f28e2b",
  Protected: "#4e79a7",
  Forbidden: "#e15759",
};

const cleanable = (x: Finding) => x.safety === "Safe" || x.safety === "Conditional";
// Deep findings (old files) need a review, but the user can still select them.
const selectable = (x: Finding) => cleanable(x) || (x.safety === "Review" && x.rule.startsWith("deep."));

/** Explainable recommendations for the last scan, and the start of a cleanup plan. */
export function Recommendations({ embedded = false }: { embedded?: boolean }) {
  const { t, lang } = useT();
  const r = t.recs;
  const { result, scanning, go, cleaning, cleanResult, cleanError } = useStore();
  const [report, setReport] = useState<Report | null>(null);
  // Null until the first report: then the recommended findings are selected.
  const [sel, setSel] = useState<Set<number> | null>(null);
  const [method, setMethod] = useState<CleanMethod>("quarantine");
  const [plan, setPlan] = useState<Plan | null>(null);
  const [planError, setPlanError] = useState("");
  const [error, setError] = useState(false);
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => {
    setBusy(true);
    ipc
      .recommendations()
      .then((x) => {
        setReport(x);
        setError(false);
        const ok = new Set(x.findings.filter(selectable).map((f) => f.node));
        setSel((s) =>
          s ? new Set([...s].filter((n) => ok.has(n))) : new Set(x.findings.filter((f) => f.recommended).map((f) => f.node)),
        );
      })
      .catch(() => {
        setReport(null);
        setError(true);
      })
      .finally(() => setBusy(false));
  }, []);
  // The application state can change while Aegis is in the background (an app closed or
  // removed), so look again when the window gets the focus.
  useEffect(() => {
    if (scanning) return;
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, [load, result, scanning]);

  const b = (n: number) => fmtBytes(n, lang);
  const head = embedded ? null : <h2>{r.title}</h2>;
  if (scanning) return head;
  if (error)
    return (
      <>
        {head}
        <p>{r.noScan}</p>
        <button onClick={() => go("dashboard")}>{r.toDashboard}</button>
      </>
    );
  if (!report) return head;

  if (plan || cleaning || cleanResult || cleanError)
    return (
      <CleanupPanel
        plan={plan}
        onClose={() => {
          setPlan(null);
          load();
        }}
      />
    );

  const f = report.findings;
  const chosen = f.filter((x) => sel?.has(x.node));
  const toggle = (node: number) =>
    setSel((s) => {
      const n = new Set(s);
      if (n.has(node)) n.delete(node);
      else n.add(node);
      return n;
    });
  const review = async () => {
    setPlanError("");
    try {
      setPlan(await ipc.cleanupPreview([...(sel ?? [])], method));
    } catch (e) {
      setPlanError(String(e));
    }
  };
  const sections: [keyof typeof r.sections, Finding[], string?][] = [
    ["recommended", f.filter((x) => x.recommended)],
    ["small", f.filter((x) => cleanable(x) && !x.recommended), r.smallHint(b(MIN_USEFUL))],
    ["review", f.filter((x) => x.safety === "Review"), r.reviewHint],
    ["protected", f.filter((x) => x.safety === "Protected" || x.safety === "Forbidden")],
  ];

  return (
    <div className="recs">
      {head}
      <p className="muted">
        {r.readOnly} {r.catalog(report.catalog_version)} ·{" "}
        <button disabled={busy} onClick={load}>
          {r.refresh}
        </button>
      </p>
      <div className="grid totals">
        {(Object.keys(r.totals) as (keyof typeof r.totals)[]).map((k) => (
          <div className="card" key={k}>
            <div className="muted">{r.totals[k]}</div>
            <strong>{b(report.totals[k])}</strong>
          </div>
        ))}
      </div>
      {f.length === 0 && <p>{r.nothing}</p>}
      {f.length > 0 &&
        sections.map(([key, items, hint]) => (
          <section key={key}>
            <h3>
              {r.sections[key]} <span className="muted">({fmtNum(items.length, lang)})</span>
            </h3>
            {hint && <p className="muted">{hint}</p>}
            {items.length === 0 ? (
              <p className="muted">{r.none}</p>
            ) : (
              items.map((x) => (
                <Item key={x.node} f={x} checked={selectable(x) ? !!sel?.has(x.node) : undefined} onToggle={() => toggle(x.node)} />
              ))
            )}
          </section>
        ))}
      {chosen.length > 0 && (
        <div className="actionbar">
          <span>{t.clean.selected(chosen.length, b(chosen.reduce((a, x) => a + x.reclaimable, 0)))}</span>
          <select value={method} onChange={(e) => setMethod(e.target.value as CleanMethod)}>
            {(["quarantine", "delete"] as const).map((m) => (
              <option key={m} value={m}>
                {t.clean.method[m]}
              </option>
            ))}
          </select>
          <button className="primary" onClick={review}>{t.clean.review}</button>
          {planError && <span className="warn">{planError}</span>}
        </div>
      )}
      <h3>{r.apps}</h3>
      <div className="apps">
        {report.apps.map((a) => (
          <span key={a.id} className="chip" title={a.found ? plain(a.found) : undefined}>
            {a.name}: {a.running ? r.running : a.installed ? r.installed : r.notInstalled}
          </span>
        ))}
      </div>
    </div>
  );
}

function Item({ f, checked, onToggle }: { f: Finding; checked?: boolean; onToggle: () => void }) {
  const { t, lang } = useT();
  const r = t.recs;
  const b = (n: number) => fmtBytes(n, lang);
  const protectedItem = f.safety === "Protected" || f.safety === "Forbidden";
  return (
    <details className="finding">
      <summary>
        {checked !== undefined && <input type="checkbox" checked={checked} onChange={onToggle} aria-label={f.name[lang]} />}
        <span className="badge" style={{ background: SAFETY_COLOR[f.safety] }}>
          {r.safety[f.safety]}
        </span>
        <strong>{f.name[lang]}</strong>
        <span className="size">{b(protectedItem ? f.allocated : f.reclaimable)}</span>
        <span className="muted path">{plain(f.path)}</span>
      </summary>
      <p>{f.reason[lang]}</p>
      <h4>{r.evidence}</h4>
      <ul>
        {f.evidence.map((e, i) => (
          <li key={i}>{evidenceText(e, t.recs.ev, b)}</li>
        ))}
      </ul>
      <p>
        <button onClick={() => useStore.getState().locateNode(f.node)}>{r.locate}</button>{" "}
        <button onClick={() => ipc.reveal(f.path).catch(() => {})}>{r.reveal}</button>
      </p>
      <dl className="meta">
        <dt>{r.rule}</dt>
        <dd>
          {f.rule} v{f.rule_version} · {r.kind[f.kind]}
        </dd>
        <dt>{r.confidence}</dt>
        <dd>{f.confidence}%</dd>
        <dt>{r.riskLabel}</dt>
        <dd>{r.risk[f.risk]}</dd>
        <dt>{r.methodLabel}</dt>
        <dd>{r.method[f.method]}</dd>
        <dt>{r.onDisk}</dt>
        <dd>
          {b(f.allocated)} · {fmtNum(f.files, lang)} {r.filesLabel.toLowerCase()}
        </dd>
        {!protectedItem && (
          <>
            <dt>{r.reclaimable}</dt>
            <dd>{b(f.reclaimable)}</dd>
          </>
        )}
      </dl>
    </details>
  );
}

function evidenceText(e: Evidence, ev: ReturnType<typeof useT>["t"]["recs"]["ev"], b: (n: number) => string) {
  switch (e.kind) {
    case "location":
      return ev.location(e.pattern);
    case "app_installed":
      return ev.installed(e.app, e.path && plain(e.path));
    case "app_not_found":
      return ev.notFound(e.app, e.checked.length);
    case "app_running":
      return ev.running(e.app);
    case "hard_links":
      return ev.hardLinks(b(e.bytes));
    case "idle":
      return ev.idle(e.days);
    case "project":
      return ev.project(e.marker);
  }
}
