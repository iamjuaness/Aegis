import { useCallback, useEffect, useState } from "react";
import { CleanMethod, Evidence, Finding, ipc, Plan, Profile, Report } from "../ipc";
import { useStore, useT } from "../store";
import { Badge, Empty, Head, plain, SAFETY_TONE, Stat, useFormat } from "../ui";
import { CleanupPanel } from "./CleanupPanel";

const PROFILES: Profile[] = ["careful", "balanced", "advanced"];

const cleanable = (x: Finding) => x.safety === "Safe" || x.safety === "Conditional";
// Aegis never selects a Review item, but the user can.
const selectable = (x: Finding) => cleanable(x) || x.safety === "Review";

/** Explainable recommendations for the last scan, and the start of a cleanup plan. */
export function Recommendations() {
  const { t, lang } = useT();
  const { b, n } = useFormat();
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
  const [search, setSearch] = useState("");
  const [bySize, setBySize] = useState(true);
  const [byProject, setByProject] = useState(false);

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

  const head = <Head title={r.title} hint={r.hint} />;
  if (scanning) return <>{head}<Empty title={t.scan.running} /></>;
  if (error)
    return (
      <>
        {head}
        <Empty title={r.noScan}>
          <p>{r.noScanHint}</p>
          <button className="primary" onClick={() => go("scan")}>
            {r.toDashboard}
          </button>
        </Empty>
      </>
    );
  if (!report)
    return (
      <>
        {head}
        <div className="skeleton" role="status" aria-label={r.loading} />
      </>
    );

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
  const setProfile = async (p: Profile) => {
    await ipc.setSetting("clean_profile", p);
    // The new profile makes its own selection.
    setSel(null);
    load();
  };
  const review = async () => {
    setPlanError("");
    try {
      setPlan(await ipc.cleanupPreview([...(sel ?? [])], method));
    } catch (e) {
      setPlanError(String(e));
    }
  };
  const text = search.trim().toLowerCase();
  const list = f
    .filter((x) => !text || `${x.name[lang]} ${plain(x.path)}`.toLowerCase().includes(text))
    .sort((x, y) => (bySize ? Math.max(y.reclaimable, y.allocated) - Math.max(x.reclaimable, x.allocated) : x.name[lang].localeCompare(y.name[lang], lang)));
  const sections: [keyof typeof r.sections, Finding[], string][] = [
    ["recommended", list.filter((x) => x.recommended), r.recommendedHint],
    ["small", list.filter((x) => cleanable(x) && !x.recommended), r.smallHint],
    ["review", list.filter((x) => x.safety === "Review"), r.reviewHint],
    ["protected", list.filter((x) => x.safety === "Protected" || x.safety === "Forbidden"), r.protectedHint],
  ];
  const byPath = new Map<string, Finding[]>();
  for (const x of list) if (x.project) byPath.set(x.project, [...(byPath.get(x.project) ?? []), x]);
  const projects = [...byPath];
  const sum = (items: Finding[]) => items.reduce((a, x) => a + x.reclaimable, 0);
  projects.sort(([p, x], [q, y]) => (bySize ? sum(y) - sum(x) : p.localeCompare(q, lang)));
  const setAll = (items: Finding[], on: boolean) =>
    setSel((s) => {
      const x = new Set(s);
      items.forEach((i) => (on ? x.add(i.node) : x.delete(i.node)));
      return x;
    });

  return (
    <>
      <Head title={r.title} hint={r.hint}>
        <button disabled={busy} onClick={load}>
          {r.refresh}
        </button>
      </Head>
      <div className="stats">
        {(Object.keys(r.totals) as (keyof typeof r.totals)[]).map((k) => (
          <Stat key={k} label={r.totals[k]} value={b(report.totals[k])} tone={k === "recommended" ? "accent" : undefined} />
        ))}
      </div>
      {f.length === 0 ? (
        <Empty title={r.nothing} />
      ) : (
        <>
          <div className="card profile">
            <strong>{r.profile}</strong>
            <div className="tabs" role="group" aria-label={r.profile}>
              {PROFILES.map((p) => (
                <button key={p} className={p === report.profile ? "active" : ""} aria-pressed={p === report.profile} disabled={busy} onClick={() => setProfile(p)}>
                  {r.profiles[p]}
                </button>
              ))}
            </div>
            <span>{r.profileHint[report.profile]}</span>
            <small className="muted">{r.profileSafe}</small>
          </div>
          <div className="filters">
            <input type="search" placeholder={r.search} aria-label={r.search} value={search} onChange={(e) => setSearch(e.target.value)} />
            <select value={bySize ? "size" : "name"} aria-label={r.sort} onChange={(e) => setBySize(e.target.value === "size")}>
              <option value="size">{r.sortSize}</option>
              <option value="name">{r.sortName}</option>
            </select>
            <select value={byProject ? "project" : "risk"} aria-label={r.groupLabel} onChange={(e) => setByProject(e.target.value === "project")}>
              <option value="risk">{r.groups.risk}</option>
              <option value="project">{r.groups.project}</option>
            </select>
            <button onClick={() => setSel(new Set(chosen.length ? [] : f.filter((x) => x.recommended).map((x) => x.node)))}>
              {chosen.length ? r.selectNone : r.selectRecommended}
            </button>
          </div>
          {byProject && <p className="muted">{projects.length ? r.projectsHint : r.noProjects}</p>}
          {byProject &&
            projects.map(([path, items]) => (
              <Project key={path} path={path} items={items} sel={sel} setAll={setAll} only={() => setSel(new Set(items.map((x) => x.node)))} toggle={toggle} />
            ))}
          {sections.map(([key, items, hint]) => {
            if (!items.length || byProject) return null;
            const can = items.filter(selectable);
            return (
              <section key={key} className="group">
                <h3>
                  {can.length > 0 && <CheckAll items={can} sel={sel} setAll={setAll} label={r.selectGroup(r.sections[key])} />}
                  {r.sections[key]}{" "}
                  <span className="muted">
                    {n(items.length)} · {b(items.reduce((a, x) => a + (can.length ? x.reclaimable : x.allocated), 0))}
                  </span>
                </h3>
                <p className="muted">{hint}</p>
                {items.map((x) => (
                  <Item key={x.node} f={x} checked={selectable(x) ? !!sel?.has(x.node) : undefined} onToggle={() => toggle(x.node)} />
                ))}
              </section>
            );
          })}
        </>
      )}
      {chosen.length > 0 && (
        <div className="actionbar">
          <strong>{t.clean.selected(chosen.length, b(chosen.reduce((a, x) => a + x.reclaimable, 0)))}</strong>
          <select value={method} aria-label={r.methodLabel} onChange={(e) => setMethod(e.target.value as CleanMethod)}>
            {(["quarantine", "delete"] as const).map((m) => (
              <option key={m} value={m}>
                {t.clean.method[m]}
              </option>
            ))}
          </select>
          <button className="primary" onClick={review}>
            {t.clean.review}
          </button>
          {planError && <span className="warn">{planError}</span>}
        </div>
      )}
      <details>
        <summary>
          {r.apps} <span className="muted">{r.catalog(report.catalog_version)}</span>
        </summary>
        <div className="apps">
          {report.apps.map((a) => (
            <span key={a.id} className="chip" title={a.found ? plain(a.found) : undefined}>
              {a.name}: {a.running ? r.running : a.installed ? r.installed : r.notInstalled}
            </span>
          ))}
        </div>
      </details>
    </>
  );
}

/** One box for many items. It shows a line when only some of them are selected. */
function CheckAll({ items, sel, setAll, label }: { items: Finding[]; sel: Set<number> | null; setAll: (i: Finding[], on: boolean) => void; label: string }) {
  const on = items.filter((x) => sel?.has(x.node)).length;
  return (
    <input
      type="checkbox"
      checked={on === items.length}
      ref={(el) => {
        if (el) el.indeterminate = on > 0 && on < items.length;
      }}
      onChange={() => setAll(items, on < items.length)}
      aria-label={label}
    />
  );
}

/** A project with its build and dependency folders. */
function Project(p: { path: string; items: Finding[]; sel: Set<number> | null; setAll: (i: Finding[], on: boolean) => void; only: () => void; toggle: (node: number) => void }) {
  const { t } = useT();
  const { b } = useFormat();
  const r = t.recs;
  const path = plain(p.path);
  const name = path.split(/[\\/]/).pop() ?? path;
  const days = p.items.flatMap((x) => x.evidence.flatMap((e) => (e.kind === "idle" ? [e.days] : [])));
  return (
    <details className="finding">
      <summary>
        <CheckAll items={p.items} sel={p.sel} setAll={p.setAll} label={r.selectGroup(name)} />
        <span className="path" title={path}>
          <strong>{name}</strong> <span className="muted">{path}</span>
        </span>
        <span className="muted">
          {r.projectItems(p.items.length)}
          {days.length > 0 && ` · ${r.changed(Math.min(...days))}`}
        </span>
        <span className="size">{b(p.items.reduce((a, x) => a + x.reclaimable, 0))}</span>
      </summary>
      <p>
        <button onClick={p.only}>{r.onlyProject}</button>
      </p>
      {p.items.map((x) => (
        <Item key={x.node} f={x} checked={!!p.sel?.has(x.node)} onToggle={() => p.toggle(x.node)} />
      ))}
    </details>
  );
}

function Item({ f, checked, onToggle }: { f: Finding; checked?: boolean; onToggle: () => void }) {
  const { t, lang } = useT();
  const { b, n } = useFormat();
  const r = t.recs;
  const protectedItem = f.safety === "Protected" || f.safety === "Forbidden";
  return (
    <details className="finding">
      <summary>
        {checked !== undefined && <input type="checkbox" checked={checked} onChange={onToggle} aria-label={f.name[lang]} />}
        <Badge tone={SAFETY_TONE[f.safety]} title={r.safetyHint[f.safety]}>
          {r.safety[f.safety]}
        </Badge>
        <span className="path">
          <strong>{f.name[lang]}</strong> <span className="muted">{plain(f.path)}</span>
        </span>
        <span className="size">{b(protectedItem ? f.allocated : f.reclaimable)}</span>
      </summary>
      <p>{f.reason[lang]}</p>
      <p className="muted">{r.safetyHint[f.safety]}</p>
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
          {b(f.allocated)} · {n(f.files)} {r.filesLabel.toLowerCase()}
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

function evidenceText(e: Evidence, ev: ReturnType<typeof useT>["t"]["recs"]["ev"], b: (x: number) => string) {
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
    case "no_program":
      return ev.noProgram(e.folder, e.programs);
    case "project":
      return ev.project(e.marker);
  }
}
