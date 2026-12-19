//! Storage analyzer. Builds a compact in-memory tree from scanner entries and answers
//! paged queries: children, flat search with filters, treemap, extension and category stats.
//! The frontend never gets the full tree. It asks for one level or one page at a time.
use aegis_scanner::{Entry, EntryKind};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf};

const NONE: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Images,
    Video,
    Audio,
    Documents,
    Archives,
    Code,
    Executables,
    System,
    Other,
}

/// Category from a lowercase extension without the dot.
pub fn category_of(ext: &str) -> Category {
    use Category::*;
    match ext {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tif" | "tiff"
        | "heic" | "raw" | "cr2" | "nef" | "psd" | "avif" => Images,
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "flv" | "m4v" | "mpg" | "mpeg" | "ts" => {
            Video
        }
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "opus" | "mid" => Audio,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
        | "txt" | "rtf" | "md" | "csv" | "epub" => Documents,
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "iso" | "cab" | "tgz"
        | "vhd" | "vhdx" | "vmdk" | "vdi" | "qcow2" | "wim" | "img" => Archives,
        "rs" | "c" | "h" | "cpp" | "hpp" | "cs" | "java" | "kt" | "py" | "js" | "jsx" | "tsx"
        | "go" | "rb" | "php" | "swift" | "html" | "css" | "json" | "xml" | "yaml" | "yml"
        | "toml" | "sql" | "sh" | "ps1" | "lua" => Code,
        "exe" | "msi" | "dll" | "so" | "appimage" | "deb" | "rpm" | "bat" | "cmd" | "com"
        | "sys" | "jar" | "apk" | "pyd" | "msix" | "node" => Executables,
        "log" | "tmp" | "dat" | "db" | "ini" | "cfg" | "bak" | "cache" | "etl" | "evtx" | "pf"
        | "mui" | "cat" | "manifest" => System,
        _ => Other,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Metric {
    Logical,
    Allocated,
    Count,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortKey {
    Name,
    Ext,
    Logical,
    Allocated,
    Count,
}

#[derive(Clone)]
struct Node {
    name_at: u32,
    name_len: u32,
    parent: u32,
    /// 0 = no extension; else index + 1 into `exts`.
    ext: u32,
    kids_at: u32,
    kids_len: u32,
    files: u32,
    dirs: u32,
    logical: u64,
    allocated: u64,
    kind: EntryKind,
    /// False for an id that the scan never delivered (gap).
    present: bool,
    /// File with more than one hard link.
    shared: bool,
    /// Last write time, seconds since the Unix epoch. 0 when unknown.
    modified: u32,
}

impl Node {
    const EMPTY: Node = Node {
        name_at: 0,
        name_len: 0,
        parent: NONE,
        ext: 0,
        kids_at: 0,
        kids_len: 0,
        files: 0,
        dirs: 0,
        logical: 0,
        allocated: 0,
        kind: EntryKind::Dir,
        present: false,
        shared: false,
        modified: 0,
    };
}

#[derive(Default)]
pub struct TreeBuilder {
    nodes: Vec<Node>,
    names: String,
    exts: Vec<String>,
    ext_ids: HashMap<String, u32>,
}

impl TreeBuilder {
    pub fn push(&mut self, e: &Entry) {
        let i = e.id as usize;
        if self.nodes.len() <= i {
            self.nodes.resize(i + 1, Node::EMPTY);
        }
        // Roots keep their full path as name; other entries keep only the last component.
        let name = match (e.parent, e.path.file_name()) {
            (Some(_), Some(n)) => n.to_string_lossy(),
            _ => e.path.to_string_lossy(),
        };
        let ext = match (e.kind, e.path.extension()) {
            (EntryKind::File, Some(x)) => {
                let x = x.to_string_lossy().to_lowercase();
                let next = self.exts.len() as u32 + 1;
                *self.ext_ids.entry(x.clone()).or_insert_with(|| {
                    self.exts.push(x);
                    next
                })
            }
            _ => 0,
        };
        self.nodes[i] = Node {
            name_at: self.names.len() as u32,
            name_len: name.len() as u32,
            parent: e.parent.unwrap_or(NONE),
            ext,
            files: (e.kind == EntryKind::File) as u32,
            dirs: 0,
            logical: e.logical_size,
            allocated: e.allocated_size,
            kind: e.kind,
            present: true,
            shared: e.shared,
            modified: e.modified,
            ..Node::EMPTY
        };
        self.names.push_str(&name);
    }

    pub fn finish(self) -> Tree {
        let TreeBuilder {
            mut nodes,
            names,
            exts,
            ..
        } = self;
        let n = nodes.len();
        // A parent always has a lower id, so one pass from the end sums each subtree.
        for i in (0..n).rev() {
            let c = nodes[i].clone();
            let p = c.parent;
            if !c.present || p == NONE || !nodes[p as usize].present {
                continue;
            }
            let pn = &mut nodes[p as usize];
            pn.logical += c.logical;
            pn.allocated += c.allocated;
            pn.files += c.files;
            pn.dirs += c.dirs + (c.kind == EntryKind::Dir) as u32;
        }
        // Children as one flat array (CSR): fewer allocations than one Vec per node.
        let mut roots = Vec::new();
        for (i, nd) in nodes.iter_mut().enumerate() {
            if nd.present && nd.parent == NONE {
                roots.push(i as u32);
            }
        }
        let mut counts = vec![0u32; n];
        for nd in &nodes {
            if nd.present && nd.parent != NONE {
                counts[nd.parent as usize] += 1;
            }
        }
        let mut at = 0u32;
        for (nd, c) in nodes.iter_mut().zip(&counts) {
            nd.kids_at = at;
            at += c;
        }
        let mut kids = vec![0u32; at as usize];
        let mut fill = vec![0u32; n];
        for i in 0..n {
            let p = nodes[i].parent;
            if nodes[i].present && p != NONE && nodes[p as usize].present {
                let pn = &nodes[p as usize];
                kids[(pn.kids_at + fill[p as usize]) as usize] = i as u32;
                fill[p as usize] += 1;
            }
        }
        for (nd, f) in nodes.iter_mut().zip(fill) {
            nd.kids_len = f;
        }
        // The builders grow by doubling: give the spare room back, the tree stays for a long time.
        let (mut nodes, mut names, mut kids) = (nodes, names, kids);
        nodes.shrink_to_fit();
        names.shrink_to_fit();
        kids.shrink_to_fit();
        let mut t = Tree {
            nodes,
            names,
            exts,
            kids,
            roots,
        };
        // Default order: biggest first.
        for i in 0..n {
            let (a, l) = (t.nodes[i].kids_at as usize, t.nodes[i].kids_len as usize);
            let mut slice = t.kids[a..a + l].to_vec();
            slice.sort_by(|x, y| {
                t.nodes[*y as usize]
                    .allocated
                    .cmp(&t.nodes[*x as usize].allocated)
            });
            t.kids[a..a + l].copy_from_slice(&slice);
        }
        t
    }
}

pub struct Tree {
    nodes: Vec<Node>,
    names: String,
    exts: Vec<String>,
    kids: Vec<u32>,
    roots: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub id: u32,
    pub name: String,
    pub kind: EntryKind,
    pub ext: Option<String>,
    pub logical: u64,
    pub allocated: u64,
    pub files: u32,
    pub dirs: u32,
    pub has_children: bool,
    /// Path relative to the query node. Only in flat (search/filter) results.
    pub rel: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub total: usize,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Query {
    pub node: u32,
    /// Case-insensitive name substring.
    #[serde(default)]
    pub search: String,
    /// Lowercase extensions without the dot. Empty = all.
    #[serde(default)]
    pub exts: Vec<String>,
    #[serde(default)]
    pub category: Option<Category>,
    #[serde(default)]
    pub min_size: u64,
    /// Children only: return directories and skip files (for the folder tree).
    #[serde(default)]
    pub dirs_only: bool,
    pub sort: Option<SortKey>,
    #[serde(default)]
    pub asc: bool,
    #[serde(default)]
    pub offset: usize,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct TreemapNode {
    /// None for the "other items" bucket.
    pub id: Option<u32>,
    pub name: String,
    pub kind: EntryKind,
    /// Files only: category from the extension (for the color).
    pub category: Option<Category>,
    pub value: u64,
    pub children: Vec<TreemapNode>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtStat {
    pub ext: String,
    pub category: Category,
    pub files: u64,
    pub logical: u64,
    pub allocated: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CatStat {
    pub category: Category,
    pub files: u64,
    pub logical: u64,
    pub allocated: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Stats {
    pub extensions: Vec<ExtStat>,
    pub categories: Vec<CatStat>,
}

impl Tree {
    pub fn len(&self) -> usize {
        self.nodes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }
    pub fn roots(&self) -> &[u32] {
        &self.roots
    }

    fn get(&self, id: u32) -> Option<&Node> {
        self.nodes.get(id as usize).filter(|n| n.present)
    }
    fn name(&self, n: &Node) -> &str {
        &self.names[n.name_at as usize..(n.name_at + n.name_len) as usize]
    }
    fn ext(&self, n: &Node) -> Option<&str> {
        (n.ext > 0).then(|| self.exts[n.ext as usize - 1].as_str())
    }
    fn kids(&self, n: &Node) -> &[u32] {
        &self.kids[n.kids_at as usize..(n.kids_at + n.kids_len) as usize]
    }
    fn value(n: &Node, m: Metric) -> u64 {
        match m {
            Metric::Logical => n.logical,
            Metric::Allocated => n.allocated,
            Metric::Count => n.files as u64,
        }
    }

    /// Full path on disk, from the root down to `id`.
    pub fn path(&self, id: u32) -> Option<PathBuf> {
        let chain = self.ancestors(id)?;
        let mut p = PathBuf::new();
        for (_, name) in chain {
            p.push(name);
        }
        Some(p)
    }

    /// Root first, `id` last.
    pub fn ancestors(&self, id: u32) -> Option<Vec<(u32, String)>> {
        let mut out = Vec::new();
        let mut cur = id;
        while cur != NONE {
            let n = self.get(cur)?;
            out.push((cur, self.name(n).to_string()));
            cur = n.parent;
        }
        out.reverse();
        Some(out)
    }

    fn row(&self, id: u32, rel: Option<String>) -> Row {
        let n = &self.nodes[id as usize];
        Row {
            id,
            name: self.name(n).to_string(),
            kind: n.kind,
            ext: self.ext(n).map(str::to_string),
            logical: n.logical,
            allocated: n.allocated,
            files: n.files,
            dirs: n.dirs,
            has_children: n.kids_len > 0,
            rel,
        }
    }

    pub fn node(&self, id: u32) -> Option<Row> {
        self.get(id).map(|_| self.row(id, None))
    }

    /// Last write time of the entry in seconds since the Unix epoch. 0 when unknown.
    pub fn modified(&self, id: u32) -> u32 {
        self.get(id).map_or(0, |n| n.modified)
    }

    /// Kind, allocated bytes and file count of the entry, without a copy of its name.
    pub fn brief(&self, id: u32) -> Option<(EntryKind, u64, u32)> {
        self.get(id).map(|n| (n.kind, n.allocated, n.files))
    }

    /// Children of `id` with their names.
    pub fn children(&self, id: u32) -> impl Iterator<Item = (u32, &str)> + '_ {
        self.get(id)
            .map(|n| self.kids(n))
            .unwrap_or_default()
            .iter()
            .map(move |&k| (k, self.name(&self.nodes[k as usize])))
    }

    /// All present ids below `id` (not `id` itself).
    fn descendants(&self, id: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(i) = stack.pop() {
            for &k in self.kids(&self.nodes[i as usize]) {
                out.push(k);
                stack.push(k);
            }
        }
        out
    }

    fn rel_path(&self, base: u32, id: u32) -> String {
        let mut parts = Vec::new();
        let mut cur = self.nodes[id as usize].parent;
        while cur != base && cur != NONE {
            let n = &self.nodes[cur as usize];
            parts.push(self.name(n));
            cur = n.parent;
        }
        parts.reverse();
        parts.join(std::path::MAIN_SEPARATOR_STR)
    }

    /// Children of `q.node`, or a flat list of matching entries in its subtree when a
    /// search or a filter is set. Sorted and paged.
    pub fn query(&self, q: &Query) -> Option<Page> {
        let base = self.get(q.node)?;
        let search = q.search.trim().to_lowercase();
        let filter_files = !q.exts.is_empty() || q.category.is_some() || q.min_size > 0;
        let flat = filter_files || !search.is_empty();
        let mut ids: Vec<u32> = if flat {
            self.descendants(q.node)
                .into_iter()
                .filter(|&i| {
                    let n = &self.nodes[i as usize];
                    if filter_files {
                        if n.kind != EntryKind::File || n.allocated.max(n.logical) < q.min_size {
                            return false;
                        }
                        let ext = self.ext(n).unwrap_or("");
                        if !q.exts.is_empty() && !q.exts.iter().any(|e| e == ext) {
                            return false;
                        }
                        if q.category.is_some_and(|c| category_of(ext) != c) {
                            return false;
                        }
                    }
                    search.is_empty() || contains_ci(self.name(n), &search)
                })
                .collect()
        } else {
            self.kids(base)
                .iter()
                .copied()
                .filter(|&i| !q.dirs_only || self.nodes[i as usize].kind == EntryKind::Dir)
                .collect()
        };
        let sort = q.sort.unwrap_or(SortKey::Allocated);
        let ns = &self.nodes;
        // shortcut: sorts the full match list on every page request; cache it if large
        // searches feel slow.
        match sort {
            SortKey::Name => ids.sort_by_cached_key(|&i| self.name(&ns[i as usize]).to_lowercase()),
            SortKey::Ext => ids.sort_by_key(|&i| self.ext(&ns[i as usize]).unwrap_or("")),
            SortKey::Logical => ids.sort_by_key(|&i| std::cmp::Reverse(ns[i as usize].logical)),
            SortKey::Allocated => ids.sort_by_key(|&i| std::cmp::Reverse(ns[i as usize].allocated)),
            SortKey::Count => ids.sort_by_key(|&i| std::cmp::Reverse(ns[i as usize].files)),
        }
        // After the sort, text keys are A-Z and sizes are biggest first. `asc` asks for ascending.
        let text = matches!(sort, SortKey::Name | SortKey::Ext);
        if text != q.asc {
            ids.reverse();
        }
        let total = ids.len();
        let rows = ids
            .into_iter()
            .skip(q.offset)
            .take(q.limit.min(1000))
            .map(|i| self.row(i, flat.then(|| self.rel_path(q.node, i))))
            .collect();
        Some(Page { total, rows })
    }

    /// Aggregated treemap below `id`: `depth` levels, at most `max_items` children per level.
    /// The smaller children of each level merge into one "other" item.
    pub fn treemap(&self, id: u32, depth: u32, max_items: usize, m: Metric) -> Option<TreemapNode> {
        let n = self.get(id)?;
        Some(self.tm(id, n, depth, max_items.max(1), m))
    }

    fn tm(&self, id: u32, n: &Node, depth: u32, max: usize, m: Metric) -> TreemapNode {
        let mut children = Vec::new();
        if depth > 0 {
            let mut kids: Vec<u32> = self
                .kids(n)
                .iter()
                .copied()
                .filter(|&k| Self::value(&self.nodes[k as usize], m) > 0)
                .collect();
            kids.sort_by_key(|&k| std::cmp::Reverse(Self::value(&self.nodes[k as usize], m)));
            let rest: u64 = kids
                .iter()
                .skip(max)
                .map(|&k| Self::value(&self.nodes[k as usize], m))
                .sum();
            for &k in kids.iter().take(max) {
                children.push(self.tm(k, &self.nodes[k as usize], depth - 1, max, m));
            }
            if rest > 0 {
                children.push(TreemapNode {
                    id: None,
                    name: String::new(),
                    kind: EntryKind::File,
                    category: None,
                    value: rest,
                    children: Vec::new(),
                });
            }
        }
        TreemapNode {
            id: Some(id),
            name: self.name(n).to_string(),
            kind: n.kind,
            category: (n.kind == EntryKind::File).then(|| category_of(self.ext(n).unwrap_or(""))),
            value: Self::value(n, m),
            children,
        }
    }

    /// Depth-first walk from the roots. `visit(id, name, parent_state)` gets the parent's
    /// state (`init` for a root) and returns the state for the children, or None to skip them.
    /// A root's name is its full path.
    pub fn walk<S>(&self, init: &S, mut visit: impl FnMut(u32, &str, &S) -> Option<S>) {
        for &r in &self.roots {
            let Some(s) = visit(r, self.name(&self.nodes[r as usize]), init) else {
                continue;
            };
            let mut stack = vec![(r, s)];
            while let Some((id, s)) = stack.pop() {
                for &k in self.kids(&self.nodes[id as usize]) {
                    if let Some(ks) = visit(k, self.name(&self.nodes[k as usize]), &s) {
                        stack.push((k, ks));
                    }
                }
            }
        }
    }

    /// After a cleanup emptied `id`: its children go from the tree and its totals become
    /// the values that are still on disk. The ancestors change by the same difference.
    // shortcut: the items that stayed (files in use) are not listed as children again; scan
    // again to see them.
    pub fn mark_cleaned(&mut self, id: u32, files: u32, logical: u64, allocated: u64) {
        let Some(n) = self.get(id) else { return };
        let (df, dl, da, dd) = (
            n.files.saturating_sub(files),
            n.logical.saturating_sub(logical),
            n.allocated.saturating_sub(allocated),
            n.dirs,
        );
        let n = &mut self.nodes[id as usize];
        (n.files, n.logical, n.allocated, n.dirs, n.kids_len) = (files, logical, allocated, 0, 0);
        let mut cur = n.parent;
        while cur != NONE {
            let a = &mut self.nodes[cur as usize];
            a.files = a.files.saturating_sub(df);
            a.logical = a.logical.saturating_sub(dl);
            a.allocated = a.allocated.saturating_sub(da);
            a.dirs = a.dirs.saturating_sub(dd);
            cur = a.parent;
        }
    }

    /// Files of the tree with a logical size of `min` bytes or more: (id, logical size).
    /// Files with other hard links are not included. Files that a cleanup removed are not
    /// included.
    pub fn files_at_least(&self, min: u64) -> Vec<(u32, u64)> {
        let mut out = Vec::new();
        let mut stack: Vec<u32> = self.roots.clone();
        while let Some(i) = stack.pop() {
            let n = &self.nodes[i as usize];
            match n.kind {
                EntryKind::File if !n.shared && n.logical >= min => out.push((i, n.logical)),
                // A folder smaller than `min` cannot hold a file of `min` bytes.
                EntryKind::Dir if n.logical >= min => stack.extend(self.kids(n)),
                _ => {}
            }
        }
        out
    }

    /// Disk bytes below `id` (or of `id` itself) that belong to files with other hard links.
    /// Deleting them does not free that space.
    pub fn shared_allocated(&self, id: u32) -> u64 {
        let Some(n) = self.get(id) else { return 0 };
        let own = if n.shared { n.allocated } else { 0 };
        own + self
            .descendants(id)
            .into_iter()
            .map(|i| &self.nodes[i as usize])
            .filter(|n| n.shared && n.kind == EntryKind::File)
            .map(|n| n.allocated)
            .sum::<u64>()
    }

    /// Per extension and per category totals for the files below `id`.
    pub fn stats(&self, id: u32, max_exts: usize) -> Option<Stats> {
        self.get(id)?;
        let mut by_ext: HashMap<u32, ExtStat> = HashMap::new();
        for i in self.descendants(id) {
            let n = &self.nodes[i as usize];
            if n.kind != EntryKind::File {
                continue;
            }
            let s = by_ext.entry(n.ext).or_insert_with(|| {
                let ext = self.ext(n).unwrap_or("").to_string();
                ExtStat {
                    category: category_of(&ext),
                    ext,
                    files: 0,
                    logical: 0,
                    allocated: 0,
                }
            });
            s.files += 1;
            s.logical += n.logical;
            s.allocated += n.allocated;
        }
        let mut extensions: Vec<ExtStat> = by_ext.into_values().collect();
        let mut by_cat: HashMap<Category, CatStat> = HashMap::new();
        for e in &extensions {
            let c = by_cat.entry(e.category).or_insert(CatStat {
                category: e.category,
                files: 0,
                logical: 0,
                allocated: 0,
            });
            c.files += e.files;
            c.logical += e.logical;
            c.allocated += e.allocated;
        }
        extensions.sort_by(|a, b| b.allocated.cmp(&a.allocated).then(a.ext.cmp(&b.ext)));
        extensions.truncate(max_exts);
        let mut categories: Vec<CatStat> = by_cat.into_values().collect();
        categories.sort_by_key(|c| std::cmp::Reverse(c.allocated));
        Some(Stats {
            extensions,
            categories,
        })
    }
}

/// Case-insensitive `contains`. `needle` must be lowercase. No allocation for ASCII needles.
fn contains_ci(hay: &str, needle: &str) -> bool {
    if !needle.is_ascii() {
        return hay.to_lowercase().contains(needle);
    }
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    let Some(&first) = n.first() else { return true };
    h.len() >= n.len()
        && h.windows(n.len())
            .any(|w| w[0].to_ascii_lowercase() == first && w.eq_ignore_ascii_case(n))
}

#[cfg(test)]
mod tests;
