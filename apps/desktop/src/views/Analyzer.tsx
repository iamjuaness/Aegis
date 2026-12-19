import { ReactElement, useEffect, useLayoutEffect, useRef, useState } from "react";
import { fmtBytes, fmtNum } from "../i18n";
import { CATEGORIES, Category, Details, ipc, Metric, Page, Row, SortKey, Stats, TreemapNode } from "../ipc";
import { useStore, useT } from "../store";
import { Rect, squarify } from "../treemap";

type Tab = "treemap" | "files" | "types";
const PAGE = 100;

// Windows canonical paths start with \\?\. Do not show this prefix to the user.
export const plain = (p: string) => p.replace(/^\\\\\?\\/, "");

const COLORS: Record<Category, string> = {
  images: "#4e79a7",
  video: "#e15759",
  audio: "#b07aa1",
  documents: "#59a14f",
  archives: "#edc948",
  code: "#76b7b2",
  executables: "#f28e2b",
  system: "#9c755f",
  other: "#bab0ac",
};

const useFmt = (metric: Metric) => {
  const { lang } = useT();
  return (n: number) => (metric === "count" ? fmtNum(n, lang) : fmtBytes(n, lang));
};

/** Storage analyzer for the last scan. Every view asks the backend for one level or one page. */
export function Analyzer({ root, partial, cleanup }: { root: Row; partial: boolean; cleanup?: ReactElement }) {
  const { t } = useT();
  const a = t.analyzer;
  const [node, setNode] = useState(root.id);
  const [selected, setSelected] = useState<number | null>(null);
  const [tab, setTab] = useState<Tab>("treemap");
  const [metric, setMetric] = useState<Metric>("allocated");
  const [exts, setExts] = useState("");
  const [crumbs, setCrumbs] = useState<[number, string][]>([]);

  const go = (id: number) => {
    setNode(id);
    setSelected(null);
  };
  useEffect(() => {
    ipc.details(node).then((d) => setCrumbs(d.ancestors));
  }, [node]);
  // The cleanup list asks the map to show an item: open its folder and select it.
  const locate = useStore((s) => s.locate);
  const rev = useStore((s) => s.rev);
  useEffect(() => {
    if (!locate) return;
    ipc.details(locate.id).then((d) => {
      const up = d.ancestors[d.ancestors.length - 2];
      setNode(up ? up[0] : locate.id);
      setSelected(locate.id);
      setTab("treemap");
    });
  }, [locate]);
  const showExt = (ext: string) => {
    setExts(ext);
    setTab("files");
  };

  return (
    <div className="analyzer">
      {partial && <p className="warn">{a.partial}</p>}
      <div className="toolbar">
        <div className="crumbs">
          {crumbs.map(([id, name], i) => (
            <span key={id}>
              {i > 0 && " › "}
              <button className="link" onClick={() => go(id)} disabled={id === node}>
                {plain(name)}
              </button>
            </span>
          ))}
        </div>
        <div className="tabs">
          {(["treemap", "files", "types"] as Tab[]).map((x) => (
            <button key={x} className={x === tab ? "active" : ""} onClick={() => setTab(x)}>
              {a[x]}
            </button>
          ))}
        </div>
        <select value={metric} onChange={(e) => setMetric(e.target.value as Metric)}>
          {(["allocated", "logical", "count"] as Metric[]).map((m) => (
            <option key={m} value={m}>
              {a.metric[m]}
            </option>
          ))}
        </select>
      </div>
      <div className={`panes ${cleanup ? "with-side" : ""}`} key={rev}>
        <aside className="tree">
          <h4>{a.folders}</h4>
          <Folder row={root} current={node} path={crumbs.map((c) => c[0])} go={go} />
        </aside>
        <section className="center">
          <div className="stage">
          {tab === "treemap" && <Treemap node={node} metric={metric} go={go} select={setSelected} />}
          {tab === "files" && (
            <Files node={node} metric={metric} exts={exts} setExts={setExts} go={go} select={setSelected} selected={selected} />
          )}
          {tab === "types" && <Types node={node} metric={metric} showExt={showExt} />}
          </div>
          <StatusBar id={selected ?? node} rootSize={root.allocated} go={go} />
        </section>
        {cleanup && <aside className="side">{cleanup}</aside>}
      </div>
    </div>
  );
}

/** Folder tree. Children load when the user opens a folder. */
function Folder({ row, current, path, go }: { row: Row; current: number; path: number[]; go: (id: number) => void }) {
  const onPath = path.includes(row.id);
  const [open, setOpen] = useState(onPath);
  const [kids, setKids] = useState<Row[] | null>(null);
  useEffect(() => {
    if (onPath) setOpen(true);
  }, [onPath]);
  useEffect(() => {
    if (open && !kids) ipc.tree({ node: row.id, dirs_only: true, limit: 200 }).then((p) => setKids(p.rows));
  }, [open, kids, row.id]);
  const hasDirs = row.dirs > 0;
  return (
    <div className="folder">
      <div className={row.id === current ? "item active" : "item"}>
        <button className="twisty" disabled={!hasDirs} onClick={() => setOpen(!open)} aria-label={open ? "collapse" : "expand"}>
          {hasDirs ? (open ? "▾" : "▸") : ""}
        </button>
        <button className="link" onClick={() => go(row.id)} title={plain(row.name)}>
          {plain(row.name)}
        </button>
      </div>
      {open && kids && (
        <div className="kids">
          {kids.map((k) => (
            <Folder key={k.id} row={k} current={current} path={path} go={go} />
          ))}
        </div>
      )}
    </div>
  );
}

function Treemap({ node, metric, go, select }: { node: number; metric: Metric; go: (id: number) => void; select: (id: number) => void }) {
  const { t } = useT();
  const fmt = useFmt(metric);
  const ref = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [data, setData] = useState<TreemapNode | null>(null);
  useLayoutEffect(() => {
    const el = ref.current!;
    const ro = new ResizeObserver(() => setSize({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  useEffect(() => {
    ipc.treemap(node, 3, 30, metric).then(setData);
  }, [node, metric]);

  const boxes: ReactElement[] = [];
  const HEAD = 16;
  const place = (items: TreemapNode[], r: Rect, level: number) => {
    const rects = squarify(items.map((i) => i.value), r);
    items.forEach((it, k) => {
      const b = rects[k];
      if (b.w < 2 || b.h < 2) return;
      const dir = it.kind === "Dir";
      const label = it.id === null ? t.analyzer.other : plain(it.name);
      boxes.push(
        <div
          key={`${level}-${it.id ?? "o" + k}-${boxes.length}`}
          className={`box ${dir ? "dir" : "file"} ${it.id === null ? "other" : ""}`}
          style={{
            left: b.x,
            top: b.y,
            width: b.w,
            height: b.h,
            background: dir || !it.category ? undefined : COLORS[it.category],
          }}
          title={`${label}\n${fmt(it.value)}`}
          onClick={(e) => {
            e.stopPropagation();
            if (it.id === null) return;
            select(it.id);
          }}
          onDoubleClick={(e) => {
            e.stopPropagation();
            if (it.id !== null && dir) go(it.id);
          }}
        >
          {b.w > 40 && b.h > 14 && <span>{label}</span>}
        </div>,
      );
      if (dir && it.children.length && b.w > 20 && b.h > HEAD + 8) {
        place(it.children, { x: b.x + 2, y: b.y + HEAD, w: b.w - 4, h: b.h - HEAD - 2 }, level + 1);
      }
    });
  };
  if (data && size.w) place(data.children, { x: 0, y: 0, w: size.w, h: size.h }, 0);

  return (
    <div className="treemap" ref={ref}>
      {data && !data.children.length && <p className="muted">{t.analyzer.empty}</p>}
      {boxes}
    </div>
  );
}

function Files(p: {
  node: number;
  metric: Metric;
  exts: string;
  setExts: (s: string) => void;
  go: (id: number) => void;
  select: (id: number) => void;
  selected: number | null;
}) {
  const { t, lang } = useT();
  const a = t.analyzer;
  const [search, setSearch] = useState("");
  const [debounced, setDebounced] = useState("");
  const [category, setCategory] = useState<Category | "">("");
  const [minSize, setMinSize] = useState(0);
  const [sort, setSort] = useState<SortKey>("allocated");
  const [asc, setAsc] = useState(false);
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<Page | null>(null);
  const [loading, setLoading] = useState(false);
  // Only the newest request may update the table. A slow old search must not win.
  const req = useRef(0);
  const wrap = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const id = setTimeout(() => setDebounced(search), 300);
    return () => clearTimeout(id);
  }, [search]);
  const exts = p.exts
    .split(/[\s,;]+/)
    .map((x) => x.replace(/^\./, "").toLowerCase())
    .filter(Boolean);
  const key = JSON.stringify([p.node, debounced, exts, category, minSize, sort, asc]);
  useEffect(() => setOffset(0), [key]);
  useEffect(() => {
    const id = ++req.current;
    setLoading(true);
    ipc
      .tree({ node: p.node, search: debounced, exts, category: category || null, min_size: minSize, sort, asc, offset, limit: PAGE })
      .then((pg) => {
        if (id !== req.current) return;
        setPage(pg);
        wrap.current?.scrollTo(0, 0);
      })
      .finally(() => id === req.current && setLoading(false));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, offset]);

  const by = (k: SortKey) => {
    if (k === sort) setAsc(!asc);
    else {
      setSort(k);
      setAsc(k === "name" || k === "ext");
    }
  };
  const th = (k: SortKey, label: string, cls = "") => (
    <th onClick={() => by(k)} className={`sortable ${cls}`}>
      {label}
      {sort === k ? (asc ? " ▲" : " ▼") : ""}
    </th>
  );
  const flat = !!(debounced.trim() || exts.length || category || minSize);
  const n = (x: number) => fmtNum(x, lang);

  return (
    <div className="files">
      <div className="filters">
        <input placeholder={a.search} value={search} onChange={(e) => setSearch(e.target.value)} />
        <input placeholder={a.exts} value={p.exts} onChange={(e) => p.setExts(e.target.value)} />
        <select value={category} onChange={(e) => setCategory(e.target.value as Category | "")}>
          <option value="">{a.allCategories}</option>
          {CATEGORIES.map((c) => (
            <option key={c} value={c}>
              {a.category[c]}
            </option>
          ))}
        </select>
        <select value={minSize} onChange={(e) => setMinSize(Number(e.target.value))}>
          {Object.entries(a.minSize).map(([v, l]) => (
            <option key={v} value={v}>
              {l}
            </option>
          ))}
        </select>
        {flat && (
          <button
            onClick={() => {
              setSearch("");
              p.setExts("");
              setCategory("");
              setMinSize(0);
            }}
          >
            {a.clear}
          </button>
        )}
      </div>
      <div ref={wrap} className={loading ? "table-wrap loading" : "table-wrap"}>
        <table>
          <thead>
            <tr>
              {th("name", a.name)}
              {th("allocated", a.onDisk, "num w-num")}
              {th("logical", a.logical, "num w-num")}
              {th("count", a.count, "num w-num")}
              {th("ext", a.type, "w-ext")}
            </tr>
          </thead>
          <tbody>
            {page?.rows.map((r) => (
              <tr
                key={r.id}
                className={r.id === p.selected ? "sel" : ""}
                onClick={() => p.select(r.id)}
                onDoubleClick={() => r.kind === "Dir" && p.go(r.id)}
              >
                <td title={r.rel === null ? r.name : `${r.name}
${r.rel}`}>
                  {r.kind === "Dir" ? "📁 " : r.kind === "Link" ? "🔗 " : ""}
                  {r.name}
                  {r.rel !== null && <div className="rel muted">{r.rel || "."}</div>}
                </td>
                <td className="num">{fmtBytes(r.allocated, lang)}</td>
                <td className="num">{fmtBytes(r.logical, lang)}</td>
                <td className="num">{r.kind === "Dir" ? n(r.files) : ""}</td>
                <td>{r.ext ?? ""}</td>
              </tr>
            ))}
          </tbody>
        </table>
        {page && !page.total && <p className="muted">{a.empty}</p>}
      </div>
      {page && page.total > PAGE && (
        <div className="pager">
          <button disabled={!offset} onClick={() => setOffset(Math.max(0, offset - PAGE))}>
            {a.prev}
          </button>
          <span>{a.range(n(offset + 1), n(Math.min(offset + PAGE, page.total)), n(page.total))}</span>
          <button disabled={offset + PAGE >= page.total} onClick={() => setOffset(offset + PAGE)}>
            {a.next}
          </button>
        </div>
      )}
    </div>
  );
}

function Types({ node, metric, showExt }: { node: number; metric: Metric; showExt: (ext: string) => void }) {
  const { t, lang } = useT();
  const a = t.analyzer;
  const fmt = useFmt(metric);
  const [stats, setStats] = useState<Stats | null>(null);
  useEffect(() => {
    ipc.stats(node).then(setStats);
  }, [node]);
  if (!stats) return null;
  const val = (s: { files: number; logical: number; allocated: number }) =>
    metric === "count" ? s.files : metric === "logical" ? s.logical : s.allocated;
  const cats = [...stats.categories].sort((x, y) => val(y) - val(x));
  const exts = [...stats.extensions].sort((x, y) => val(y) - val(x));
  const max = Math.max(1, ...cats.map(val));
  return (
    <div className="types">
      <div className="cats">
        {cats.map((c) => (
          <div key={c.category} className="bar">
            <span className="swatch" style={{ background: COLORS[c.category] }} />
            <span className="label">{a.category[c.category]}</span>
            <span className="track">
              <span style={{ width: `${(val(c) / max) * 100}%`, background: COLORS[c.category] }} />
            </span>
            <span className="num">{fmt(val(c))}</span>
          </div>
        ))}
      </div>
      <div className="table-wrap">
        <table>
          <thead>
            <tr>
              <th>{a.type}</th>
              <th />
              <th className="num w-num">{a.count}</th>
              <th className="num w-num">{a.onDisk}</th>
              <th className="num w-num">{a.logical}</th>
            </tr>
          </thead>
          <tbody>
            {exts.map((e) => (
              <tr key={e.ext} onClick={() => e.ext && showExt(e.ext)} className={e.ext ? "click" : ""}>
                <td>{e.ext || a.noExt}</td>
                <td>
                  <span className="swatch" style={{ background: COLORS[e.category] }} /> {a.category[e.category]}
                </td>
                <td className="num">{fmtNum(e.files, lang)}</td>
                <td className="num">{fmtBytes(e.allocated, lang)}</td>
                <td className="num">{fmtBytes(e.logical, lang)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

/** One line under the map: what is selected, how big, and where it is. */
function StatusBar({ id, rootSize, go }: { id: number; rootSize: number; go: (id: number) => void }) {
  const { t, lang } = useT();
  const a = t.analyzer;
  const [d, setD] = useState<Details | null>(null);
  useEffect(() => {
    ipc.details(id).then(setD, () => setD(null));
  }, [id]);
  if (!d) return <div className="statusbar" />;
  const r = d.row;
  const pct = rootSize ? ((r.allocated / rootSize) * 100).toLocaleString(lang, { maximumFractionDigits: 1 }) + " %" : "-";
  return (
    <div className="statusbar">
      <strong className="path" title={plain(d.path)}>
        {plain(d.path)}
      </strong>
      <span>{fmtBytes(r.allocated, lang)}</span>
      <span className="muted">{a.share(pct)}</span>
      {r.kind === "Dir" && <button onClick={() => go(r.id)}>{a.open}</button>}
      <button onClick={() => ipc.reveal(d.path).catch(() => {})}>{t.recs.reveal}</button>
    </div>
  );
}
