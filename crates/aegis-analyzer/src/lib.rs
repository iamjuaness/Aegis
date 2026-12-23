//! Storage analyzer. Builds a compact in-memory tree from scanner entries and answers
//! paged queries: children, flat search with filters, treemap, extension and category stats.
//! The frontend never gets the full tree. It asks for one level or one page at a time.
use aegis_scanner::{Entry, EntryKind};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf};

mod refresh;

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
    Modified,
}

/// One entry. A disk has millions of them, so this struct holds only what a file needs.
/// The values of a folder are in `DirInfo`.
#[derive(Clone, Copy)]
struct Node {
    logical: u64,
    allocated: u64,
    name_at: u32,
    parent: u32,
    /// File: 0 = no extension; else index + 1 into `exts`. Folder: index into `dirs`.
    ext: u32,
    /// Last write time, seconds since the Unix epoch. 0 when unknown.
    modified: u32,
    name_len: u16,
    kind: EntryKind,
    /// False for an id that the scan never delivered (gap), and for an entry that is gone.
    present: bool,
    /// File with more than one hard link.
    shared: bool,
}

impl Node {
    const EMPTY: Node = Node {
        logical: 0,
        allocated: 0,
        name_at: 0,
        parent: NONE,
        ext: 0,
        modified: 0,
        name_len: 0,
        kind: EntryKind::Link,
        present: false,
        shared: false,
    };
}

#[derive(Clone, Copy, Default)]
struct DirInfo {
    kids_at: u32,
    kids_len: u32,
    files: u32,
    dirs: u32,
}

const CHUNK_BITS: usize = 16;

/// A list of nodes in blocks. A `Vec` copies all its items when it grows, and for that moment
/// it needs more than twice the memory. This list never copies.
#[derive(Default)]
struct Nodes {
    chunks: Vec<Vec<Node>>,
}

impl Nodes {
    fn len(&self) -> usize {
        self.chunks
            .last()
            .map_or(0, |c| ((self.chunks.len() - 1) << CHUNK_BITS) + c.len())
    }
    fn push(&mut self, n: Node) {
        if self
            .chunks
            .last()
            .is_none_or(|c| c.len() == 1 << CHUNK_BITS)
        {
            self.chunks.push(Vec::with_capacity(1 << CHUNK_BITS));
        }
        self.chunks.last_mut().unwrap().push(n);
    }
    fn get(&self, i: usize) -> Option<&Node> {
        self.chunks
            .get(i >> CHUNK_BITS)?
            .get(i & ((1 << CHUNK_BITS) - 1))
    }
    fn iter(&self) -> impl Iterator<Item = &Node> {
        self.chunks.iter().flatten()
    }
}
impl std::ops::Index<usize> for Nodes {
    type Output = Node;
    fn index(&self, i: usize) -> &Node {
        &self.chunks[i >> CHUNK_BITS][i & ((1 << CHUNK_BITS) - 1)]
    }
}
impl std::ops::IndexMut<usize> for Nodes {
    fn index_mut(&mut self, i: usize) -> &mut Node {
        &mut self.chunks[i >> CHUNK_BITS][i & ((1 << CHUNK_BITS) - 1)]
    }
}

const TEXT_BITS: usize = 20;

/// The names, in blocks of 1 MiB. A name is always in one block.
#[derive(Default)]
struct Names {
    chunks: Vec<String>,
}

impl Names {
    fn push(&mut self, name: &str) -> (u32, u16) {
        // A name of NTFS has at most 765 bytes in UTF-8. Only a root can be longer.
        let mut end = name.len().min(u16::MAX as usize);
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        let name = &name[..end];
        if self
            .chunks
            .last()
            .is_none_or(|c| c.len() + name.len() > 1 << TEXT_BITS)
        {
            self.chunks.push(String::with_capacity(1 << TEXT_BITS));
        }
        let c = self.chunks.len() - 1;
        let at = self.chunks[c].len();
        self.chunks[c].push_str(name);
        // `at` can be the size of the block only for an empty name: any position is good then.
        let at = if name.is_empty() { 0 } else { at };
        ((c << TEXT_BITS | at) as u32, name.len() as u16)
    }
    fn get(&self, at: u32, len: u16) -> &str {
        let (c, o) = (
            at as usize >> TEXT_BITS,
            at as usize & ((1 << TEXT_BITS) - 1),
        );
        &self.chunks[c][o..o + len as usize]
    }
}

/// Takes the entries of a scan in any order. `finish` makes the totals and the child lists.
#[derive(Default)]
pub struct TreeBuilder {
    tree: Tree,
}

impl TreeBuilder {
    pub fn push(&mut self, e: &Entry) {
        self.tree.put(e);
    }

    pub fn finish(self) -> Tree {
        let mut t = self.tree;
        for (i, nd) in t.nodes.iter().enumerate() {
            if nd.present && nd.parent == NONE {
                t.roots.push(i as u32);
            }
        }
        t.link(0);
        t
    }
}

/// A change of the totals of a folder.
#[derive(Clone, Copy, Default)]
struct Delta {
    files: i64,
    dirs: i64,
    logical: i64,
    allocated: i64,
}

#[derive(Default)]
pub struct Tree {
    nodes: Nodes,
    names: Names,
    exts: Vec<String>,
    ext_ids: HashMap<String, u32>,
    dirs: Vec<DirInfo>,
    kids: Vec<u32>,
    roots: Vec<u32>,
    /// Hard link checks: node -> (files, allocated, bytes that a cleanup does not free). A
    /// check is good only while the first two values are the same.
    checked: HashMap<u32, (u32, u64, u64)>,
}

impl Tree {
    /// Stores one entry at its id. Its parent does not know it yet: see `link`.
    fn put(&mut self, e: &Entry) {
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
            (EntryKind::Dir, _) => {
                self.dirs.push(DirInfo::default());
                self.dirs.len() as u32 - 1
            }
            _ => 0,
        };
        let (name_at, name_len) = self.names.push(&name);
        while self.nodes.len() <= e.id as usize {
            self.nodes.push(Node::EMPTY);
        }
        self.nodes[e.id as usize] = Node {
            logical: e.logical_size,
            allocated: e.allocated_size,
            name_at,
            parent: e.parent.unwrap_or(NONE),
            ext,
            modified: e.modified,
            name_len,
            kind: e.kind,
            present: true,
            shared: e.shared,
        };
    }

    /// Connects the entries from id `first` to their parents: adds the totals and makes the
    /// child lists. The parents of these entries must have no children yet. The totals of a
    /// parent below `first` change, but the totals above that parent do not.
    fn link(&mut self, first: usize) {
        let n = self.nodes.len();
        let mut touched: Vec<u32> = Vec::new();
        // A parent always has a lower id, so one pass from the end sums each subtree.
        for i in (first..n).rev() {
            let c = self.nodes[i];
            if !c.present || c.parent == NONE {
                continue;
            }
            let p = self.nodes[c.parent as usize];
            if !p.present || p.kind != EntryKind::Dir {
                continue;
            }
            let (files, dirs) = (self.files(&c), self.dir(&c).map_or(0, |d| d.dirs));
            let pn = &mut self.nodes[c.parent as usize];
            pn.logical += c.logical;
            pn.allocated += c.allocated;
            let d = &mut self.dirs[p.ext as usize];
            d.files += files;
            d.dirs += dirs + (c.kind == EntryKind::Dir) as u32;
            d.kids_len += 1;
            if d.kids_len == 1 {
                touched.push(p.ext);
            }
        }
        // Children as one flat array: fewer allocations than one Vec per folder.
        let mut at = self.kids.len();
        for &t in &touched {
            let d = &mut self.dirs[t as usize];
            d.kids_at = at as u32;
            at += d.kids_len as usize;
            d.kids_len = 0;
        }
        self.kids.reserve_exact(at - self.kids.len());
        self.kids.resize(at, 0);
        for i in first..n {
            let c = self.nodes[i];
            if !c.present || c.parent == NONE {
                continue;
            }
            let p = self.nodes[c.parent as usize];
            if p.present && p.kind == EntryKind::Dir {
                let d = &mut self.dirs[p.ext as usize];
                self.kids[(d.kids_at + d.kids_len) as usize] = i as u32;
                d.kids_len += 1;
            }
        }
        // Default order: biggest first.
        for t in touched {
            let d = self.dirs[t as usize];
            let nodes = &self.nodes;
            self.kids[d.kids_at as usize..(d.kids_at + d.kids_len) as usize]
                .sort_by_key(|&k| std::cmp::Reverse(nodes[k as usize].allocated));
        }
    }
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
    /// Last write time in seconds since the Unix epoch. 0 when unknown.
    pub modified: u32,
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
    /// Only files with a last write in this range, in seconds since the Unix epoch. 0 = no
    /// limit. A file with an unknown time is then not in the result.
    #[serde(default)]
    pub modified_from: u32,
    #[serde(default)]
    pub modified_to: u32,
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
    /// The values of a folder. None for a file or a link.
    fn dir(&self, n: &Node) -> Option<&DirInfo> {
        (n.kind == EntryKind::Dir)
            .then(|| self.dirs.get(n.ext as usize))
            .flatten()
    }
    fn files(&self, n: &Node) -> u32 {
        match n.kind {
            EntryKind::File => 1,
            _ => self.dir(n).map_or(0, |d| d.files),
        }
    }
    pub fn roots(&self) -> &[u32] {
        &self.roots
    }

    fn get(&self, id: u32) -> Option<&Node> {
        self.nodes.get(id as usize).filter(|n| n.present)
    }
    fn name(&self, n: &Node) -> &str {
        self.names.get(n.name_at, n.name_len)
    }
    fn ext(&self, n: &Node) -> Option<&str> {
        (n.kind == EntryKind::File && n.ext > 0).then(|| self.exts[n.ext as usize - 1].as_str())
    }
    fn kids(&self, n: &Node) -> &[u32] {
        self.dir(n).map_or(&[], |d| {
            &self.kids[d.kids_at as usize..(d.kids_at + d.kids_len) as usize]
        })
    }
    fn value(&self, n: &Node, m: Metric) -> u64 {
        match m {
            Metric::Logical => n.logical,
            Metric::Allocated => n.allocated,
            Metric::Count => self.files(n) as u64,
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
            files: self.files(n),
            dirs: self.dir(n).map_or(0, |d| d.dirs),
            has_children: !self.kids(n).is_empty(),
            modified: n.modified,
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
        self.get(id).map(|n| (n.kind, n.allocated, self.files(n)))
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
        let dated = q.modified_from > 0 || q.modified_to > 0;
        let until = if q.modified_to > 0 {
            q.modified_to
        } else {
            u32::MAX
        };
        let filter_files = !q.exts.is_empty() || q.category.is_some() || q.min_size > 0 || dated;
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
                        let when = n.modified;
                        if dated && (when == 0 || when < q.modified_from || when > until) {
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
            SortKey::Modified => ids.sort_by_key(|&i| std::cmp::Reverse(ns[i as usize].modified)),
            SortKey::Count => ids.sort_by_key(|&i| std::cmp::Reverse(self.files(&ns[i as usize]))),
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
                .filter(|&k| self.value(&self.nodes[k as usize], m) > 0)
                .collect();
            kids.sort_by_key(|&k| std::cmp::Reverse(self.value(&self.nodes[k as usize], m)));
            let rest: u64 = kids
                .iter()
                .skip(max)
                .map(|&k| self.value(&self.nodes[k as usize], m))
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
            value: self.value(n, m),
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
        let Some(n) = self.get(id).copied() else {
            return;
        };
        let was = (self.files(&n), self.dir(&n).map_or(0, |d| d.dirs));
        for k in self.descendants(id) {
            self.nodes[k as usize].present = false;
        }
        match n.kind {
            EntryKind::Dir => {
                self.dirs[n.ext as usize] = DirInfo {
                    files,
                    ..DirInfo::default()
                }
            }
            // A single file that is gone.
            _ if files == 0 => self.nodes[id as usize].kind = EntryKind::Link,
            _ => {}
        }
        let nd = &mut self.nodes[id as usize];
        (nd.logical, nd.allocated) = (logical, allocated);
        self.bump(
            n.parent,
            Delta {
                files: files as i64 - was.0 as i64,
                dirs: -(was.1 as i64),
                logical: logical as i64 - n.logical as i64,
                allocated: allocated as i64 - n.allocated as i64,
            },
        );
    }

    /// Adds a difference to the totals of `id` and of all the folders above it.
    fn bump(&mut self, id: u32, d: Delta) {
        let mut cur = id;
        while cur != NONE {
            let a = &mut self.nodes[cur as usize];
            a.logical = a.logical.saturating_add_signed(d.logical);
            a.allocated = a.allocated.saturating_add_signed(d.allocated);
            let (kind, ext) = (a.kind, a.ext);
            cur = a.parent;
            if kind == EntryKind::Dir {
                let i = &mut self.dirs[ext as usize];
                i.files = i.files.saturating_add_signed(d.files as i32);
                i.dirs = i.dirs.saturating_add_signed(d.dirs as i32);
            }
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

    fn checked_links(&self, id: u32) -> Option<u64> {
        let n = self.get(id)?;
        let &(files, allocated, bytes) = self.checked.get(&id)?;
        (files == self.files(n) && allocated == n.allocated).then_some(bytes)
    }

    /// The files below `id` (or `id` itself), with their size on disk, when nobody checked
    /// their hard links yet.
    pub fn unchecked_files(&self, id: u32) -> Option<Vec<(PathBuf, u64)>> {
        self.get(id)?;
        if self.checked_links(id).is_some() {
            return None;
        }
        let mut out = Vec::new();
        let mut stack = vec![(id, self.path(id)?)];
        while let Some((i, p)) = stack.pop() {
            let n = &self.nodes[i as usize];
            if n.kind == EntryKind::File {
                out.push((p, n.allocated));
                continue;
            }
            stack.extend(self.children(i).map(|(k, name)| (k, p.join(name))));
        }
        Some(out)
    }

    /// Keeps the result of a hard link check of `id`: the bytes that a cleanup does not free.
    pub fn set_checked(&mut self, id: u32, bytes: u64) {
        if let Some(n) = self.get(id) {
            let v = (self.files(n), n.allocated, bytes.min(n.allocated));
            self.checked.insert(id, v);
        }
    }

    /// Disk bytes below `id` (or of `id` itself) that belong to files with other hard links.
    /// Deleting them does not free that space.
    pub fn shared_allocated(&self, id: u32) -> u64 {
        let Some(n) = self.get(id) else { return 0 };
        if let Some(b) = self.checked_links(id) {
            return b;
        }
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
