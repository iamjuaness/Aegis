import { KeyboardEvent, ReactElement, useEffect, useLayoutEffect, useRef, useState } from "react";
import { fmtBytes, fmtNum } from "../i18n";
import { CATEGORIES, Category, Details, ipc, Metric, Page, Row, SortKey, Stats, TreemapNode } from "../ipc";
import { useStore, useT } from "../store";
import { Rect, squarify } from "../treemap";
import { catColor, catInk, plain } from "../ui";

type Tab = "treemap" | "files" | "types";
const PAGE = 100;

const useFmt = (metric: Metric) => {
  const { lang } = useT();
  return (n: number) => (metric === "count" ? fmtNum(n, lang) : fmtBytes(n, lang));
};

/** Storage analyzer for the last scan. Every view asks the backend for one level or one page. */
export function Analyzer({ root, partial }: { root: Row; partial: boolean }) {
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
        <div className="crumbs" role="navigation" aria-label={a.path}>
          {crumbs.map(([id, name], i) => (
            <span key={id}>
              {i > 0 && " › "}
              <button className="link" onClick={() => go(id)} disabled={id === node}>
                {plain(name)}
              </button>
            </span>
          ))}
        </div>
        <div className="tabs" role="group">
          {(["treemap", "files", "types"] as Tab[]).map((x) => (
            <button key={x} className={x === tab ? "active" : ""} aria-pressed={x === tab} onClick={() => setTab(x)}>
              {a[x]}
            </button>
          ))}
        </div>
        <select value={metric} aria-label={a.metricLabel} onChange={(e) => setMetric(e.target.value as Metric)}>
          {(["allocated", "logical", "count"] as Metric[]).map((m) => (
            <option key={m} value={m}>
              {a.metric[m]}
            </option>
          ))}
        </select>
      </div>
      <div className="panes" key={rev}>
        <aside className="tree">
          <h4>{a.folders}</h4>
          <Folder row={root} current={node} path={crumbs.map((c) => c[0])} go={go} />
        </aside>
        <section className="center">
          <div className="stage">
          {tab === "treemap" && <Treemap node={node} up={crumbs[crumbs.length - 2]?.[0]} metric={metric} go={go} select={setSelected} />}
          {tab === "files" && (
            <Files node={node} metric={metric} exts={exts} setExts={setExts} go={go} select={setSelected} selected={selected} />
          )}
          {tab === "types" && <Types node={node} metric={metric} showExt={showExt} />}
          </div>
          <StatusBar id={selected ?? node} rootSize={root.allocated} go={go} />
        </section>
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
  const { t } = useT();
  const hasDirs = row.dirs > 0;
  return (
    <div className="folder">
      <div className={row.id === current ? "item active" : "item"}>
        <button className="twisty" disabled={!hasDirs} onClick={() => setOpen(!open)} aria-expanded={hasDirs ? open : undefined} aria-label={t.analyzer.expand(plain(row.name))}>
          {hasDirs ? (open ? "▾" : "▸") : ""}
        </button>
        <button className="link" aria-current={row.id === current || undefined} onClick={() => go(row.id)} title={plain(row.name)}>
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

/** The map is a tree for the keyboard and for a screen reader: one stop with Tab, then the
 *  arrow keys. Each item tells its name, its size and its part of the folder. */
function Treemap({ node, up, metric, go, select }: { node: number; up?: number; metric: Metric; go: (id: number) => void; select: (id: number) => void }) {
  const { t, lang } = useT();
  const fmt = useFmt(metric);
  const [focus, setFocus] = useState(0);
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
    ipc.treemap(node, 3, 30, metric).then((d) => {
      setData(d);
      setFocus(0);
    });
  }, [node, metric]);
  // The keyboard stays in the map when it opens a folder.
  const inMap = useRef(false);
  useEffect(() => {
    if (inMap.current) ref.current?.querySelector<HTMLElement>(".box")?.focus();
    inMap.current = false;
  }, [data]);
  const open = (id: number) => {
    inMap.current = !!ref.current?.contains(document.activeElement);
    go(id);
  };
  // Down and Up: the next and the previous item. Right: into a folder. Left: out of it.
  const key = (e: KeyboardEvent<HTMLDivElement>) => {
    const at = levels[focus];
    const find = (from: number, step: number, ok: (l: number) => boolean, stop: (l: number) => boolean) => {
      for (let i = from; i >= 0 && i < levels.length && !stop(levels[i]); i += step) if (ok(levels[i])) return i;
      return focus;
    };
    const move: Record<string, () => number> = {
      ArrowDown: () => find(focus + 1, 1, (l) => l === at, (l) => l < at),
      ArrowUp: () => find(focus - 1, -1, (l) => l === at, (l) => l < at),
      ArrowRight: () => (levels[focus + 1] > at ? focus + 1 : focus),
      ArrowLeft: () => find(focus - 1, -1, (l) => l < at, () => false),
      Home: () => 0,
      End: () => levels.lastIndexOf(0),
    };
    if (e.key === "Backspace" && up !== undefined) open(up);
    else if (e.key === "Enter") (document.activeElement as HTMLElement).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    else if (move[e.key]) {
      const i = move[e.key]();
      setFocus(i);
      ref.current?.querySelectorAll<HTMLElement>(".box")[i]?.focus();
    } else return;
    e.preventDefault();
  };

  const boxes: ReactElement[] = [];
  /** Depth of each box, in the order of `boxes`. */
  const levels: number[] = [];
  const HEAD = 16;
  const place = (items: TreemapNode[], r: Rect, level: number) => {
    const rects = squarify(items.map((i) => i.value), r);
    items.forEach((it, k) => {
      const b = rects[k];
      if (b.w < 2 || b.h < 2) return;
      const dir = it.kind === "Dir";
      const label = it.id === null ? t.analyzer.other : plain(it.name);
      const index = boxes.length;
      const pct = ((it.value / Math.max(1, data!.value)) * 100).toLocaleString(lang, { maximumFractionDigits: 1 }) + " %";
      levels.push(level);
      boxes.push(
        <div
          key={`${level}-${it.id ?? "o" + k}-${boxes.length}`}
          className={`box ${dir ? "dir" : "file"} ${it.id === null ? "other" : ""}`}
          style={{
            left: b.x,
            top: b.y,
            width: b.w,
            height: b.h,
            background: dir || !it.category ? undefined : catColor(it.category),
            color: dir || !it.category ? undefined : catInk(it.category),
          }}
          title={`${label}\n${fmt(it.value)}`}
          role="treeitem"
          aria-level={level + 1}
          aria-label={t.analyzer.mapItem(label, fmt(it.value), pct)}
          tabIndex={index === focus ? 0 : -1}
          onFocus={(e) => {
            e.stopPropagation();
            setFocus(index);
            if (it.id !== null) select(it.id);
          }}
          onClick={(e) => {
            e.stopPropagation();
            if (it.id === null) return;
            select(it.id);
          }}
          onDoubleClick={(e) => {
            e.stopPropagation();
            if (it.id !== null && dir) open(it.id);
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
    <div className="treemap" ref={ref} role="tree" aria-label={t.analyzer.mapLabel} onKeyDown={key}>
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
  const [age, setAge] = useState("");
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
  const key = JSON.stringify([p.node, debounced, exts, category, minSize, age, sort, asc]);
  useEffect(() => setOffset(0), [key]);
  useEffect(() => {
    const id = ++req.current;
    setLoading(true);
    // "<30": the last 30 days. ">365": not in the last 365 days.
    const limit = Math.floor(Date.now() / 1000) - Number(age.slice(1)) * 86400;
    const dates = age[0] === "<" ? { modified_from: limit } : age ? { modified_to: limit } : {};
    ipc
      .tree({ node: p.node, search: debounced, exts, category: category || null, min_size: minSize, ...dates, sort, asc, offset, limit: PAGE })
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
    <th className={`sortable ${cls}`} aria-sort={sort === k ? (asc ? "ascending" : "descending") : "none"}>
      <button className="link" onClick={() => by(k)}>
        {label}
        {sort === k ? (asc ? " ▲" : " ▼") : ""}
      </button>
    </th>
  );
  const flat = !!(debounced.trim() || exts.length || category || minSize || age);
  const n = (x: number) => fmtNum(x, lang);

  return (
    <div className="files">
      <div className="filters">
        <input type="search" aria-label={a.search} placeholder={a.search} value={search} onChange={(e) => setSearch(e.target.value)} />
        <input aria-label={a.exts} placeholder={a.exts} value={p.exts} onChange={(e) => p.setExts(e.target.value)} />
        <select value={category} aria-label={a.typeLabel} onChange={(e) => setCategory(e.target.value as Category | "")}>
          <option value="">{a.allCategories}</option>
          {CATEGORIES.map((c) => (
            <option key={c} value={c}>
              {a.category[c]}
            </option>
          ))}
        </select>
        <select value={minSize} aria-label={a.sizeLabel} onChange={(e) => setMinSize(Number(e.target.value))}>
          {Object.entries(a.minSize).map(([v, l]) => (
            <option key={v} value={v}>
              {l}
            </option>
          ))}
        </select>
        <select aria-label={a.modified} value={age} onChange={(e) => setAge(e.target.value)}>
          {a.ages.map(([v, l]) => (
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
              setAge("");
            }}
          >
            {a.clear}
          </button>
        )}
      </div>
      {flat && <p className="muted">{a.within}</p>}
      <div ref={wrap} className={loading ? "table-wrap loading" : "table-wrap"}>
        <table>
          <thead>
            <tr>
              {th("name", a.name)}
              {th("allocated", a.onDisk, "num w-num")}
              {th("logical", a.logical, "num w-num")}
              {th("count", a.count, "num w-num")}
              {th("modified", a.modified, "num w-date")}
              {th("ext", a.type, "w-ext")}
            </tr>
          </thead>
          <tbody>
            {page?.rows.map((r) => (
              <tr
                key={r.id}
                className={r.id === p.selected ? "sel" : ""}
                tabIndex={0}
                aria-selected={r.id === p.selected}
                onClick={() => p.select(r.id)}
                onFocus={() => p.select(r.id)}
                onDoubleClick={() => r.kind === "Dir" && p.go(r.id)}
                onKeyDown={(e) => e.key === "Enter" && r.kind === "Dir" && p.go(r.id)}
              >
                <td title={r.rel === null ? r.name : `${r.name}
${r.rel}`}>
                  {r.kind !== "File" && (
                    <span role="img" aria-label={a.kind[r.kind]}>
                      {r.kind === "Dir" ? "📁 " : "🔗 "}
                    </span>
                  )}
                  {r.name}
                  {r.rel !== null && <div className="rel muted">{r.rel || "."}</div>}
                </td>
                <td className="num">{fmtBytes(r.allocated, lang)}</td>
                <td className="num">{fmtBytes(r.logical, lang)}</td>
                <td className="num">{r.kind === "Dir" ? n(r.files) : ""}</td>
                <td className="num">{r.modified ? new Date(r.modified * 1000).toLocaleDateString(lang) : ""}</td>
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
            <span className="swatch" style={{ background: catColor(c.category) }} />
            <span className="label">{a.category[c.category]}</span>
            <span className="track">
              <span style={{ width: `${(val(c) / max) * 100}%`, background: catColor(c.category) }} />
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
              <tr
                key={e.ext}
                className={e.ext ? "click" : ""}
                tabIndex={e.ext ? 0 : undefined}
                onClick={() => e.ext && showExt(e.ext)}
                onKeyDown={(k) => k.key === "Enter" && e.ext && showExt(e.ext)}
              >
                <td>{e.ext || a.noExt}</td>
                <td>
                  <span className="swatch" style={{ background: catColor(e.category) }} /> {a.category[e.category]}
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
