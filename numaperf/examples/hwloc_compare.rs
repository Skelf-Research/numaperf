//! Cross-check numaperf's topology against hwloc.
//!
//! Runs `lstopo-no-graphics --of xml --whole-system --no-io -` (hwloc 2.x),
//! reads its NUMA nodes, and compares them with `Topology::discover()`:
//!
//! - the set of NUMA node OS indexes,
//! - each node's CPUs,
//! - each node's memory (hwloc's `local_memory` plus its huge pages, which
//!   should equal the node's `MemTotal` that numaperf reads),
//! - the node distance matrix, when hwloc reports one (hwloc omits it on a
//!   single-node machine).
//!
//! Exits with status 1 on any mismatch and 2 when hwloc is not installed.
//! Set `NUMAPERF_LSTOPO` to use a different `lstopo` binary.
//!
//! Run with: cargo run -p numaperf --example hwloc_compare
//! (Debian/Ubuntu: `sudo apt-get install hwloc-nox`.)

use std::collections::BTreeMap;
use std::process::Command;

use numaperf::Topology;

/// One NUMA node as hwloc reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HwlocNode {
    pub os_index: u32,
    pub cpus: Vec<u32>,
    /// `local_memory` (excludes huge pages).
    pub local_memory: u64,
    /// Bytes in huge pages (page sizes above 4 KiB) on this node.
    pub huge_page_bytes: u64,
}

/// hwloc's view of the machine's NUMA layout.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HwlocTopology {
    pub nodes: Vec<HwlocNode>,
    /// OS-indexed node distance matrix, if hwloc reported one.
    pub distances: Option<(Vec<u32>, Vec<u64>)>,
}

fn attr<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let start = line.find(&key)? + key.len();
    let end = line[start..].find('"')? + start;
    Some(&line[start..end])
}

/// Parse an hwloc bitmap such as `0x00ffffff` or `0x000000ff,0xffffffff`
/// (comma-separated 32-bit words, most significant first).
pub fn parse_hwloc_bitmap(s: &str) -> Result<Vec<u32>, String> {
    let words: Vec<&str> = s.split(',').collect();
    let mut bits = Vec::new();
    for (i, word) in words.iter().rev().enumerate() {
        let hex = word.trim().trim_start_matches("0x");
        if hex.is_empty() {
            continue;
        }
        let v =
            u32::from_str_radix(hex, 16).map_err(|e| format!("bad bitmap word {word:?}: {e}"))?;
        for b in 0..32 {
            if v & (1 << b) != 0 {
                bits.push((i as u32) * 32 + b);
            }
        }
    }
    bits.sort_unstable();
    Ok(bits)
}

fn numbers<T: std::str::FromStr>(line: &str) -> Vec<T> {
    let inner = line
        .split_once('>')
        .map(|(_, rest)| rest.split('<').next().unwrap_or(""))
        .unwrap_or("");
    inner
        .split_whitespace()
        .filter_map(|t| t.parse().ok())
        .collect()
}

/// Parse the NUMA nodes and distance matrix out of `lstopo --of xml` output.
pub fn parse_lstopo_xml(xml: &str) -> Result<HwlocTopology, String> {
    let mut topo = HwlocTopology::default();
    let mut current: Option<HwlocNode> = None;
    let mut in_distances = false;
    let mut dist_idx: Vec<u32> = Vec::new();
    let mut dist_val: Vec<u64> = Vec::new();

    for raw in xml.lines() {
        let line = raw.trim();
        if line.starts_with("<object ") || line.starts_with("</object>") {
            if let Some(node) = current.take() {
                topo.nodes.push(node);
            }
        }
        if line.starts_with("<object ") && attr(line, "type") == Some("NUMANode") {
            let os_index = attr(line, "os_index")
                .ok_or("NUMANode without os_index")?
                .parse::<u32>()
                .map_err(|e| e.to_string())?;
            let cpus = parse_hwloc_bitmap(attr(line, "cpuset").unwrap_or("0x0"))?;
            let local_memory = attr(line, "local_memory")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            current = Some(HwlocNode {
                os_index,
                cpus,
                local_memory,
                huge_page_bytes: 0,
            });
            if line.ends_with("/>") {
                topo.nodes.push(current.take().expect("just set"));
            }
            continue;
        }
        if line.starts_with("<page_type ") {
            if let Some(node) = current.as_mut() {
                let size: u64 = attr(line, "size").and_then(|v| v.parse().ok()).unwrap_or(0);
                let count: u64 = attr(line, "count")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                if size > 4096 {
                    node.huge_page_bytes += size * count;
                }
            }
            continue;
        }
        // hwloc 2.x: <distances2 type="NUMANode" ... name="NUMALatency" indexing="os">
        if line.starts_with("<distances2 ")
            && attr(line, "type") == Some("NUMANode")
            && topo.distances.is_none()
        {
            in_distances = true;
            dist_idx.clear();
            dist_val.clear();
            continue;
        }
        if in_distances {
            if line.starts_with("<indexes") {
                dist_idx.extend(numbers::<u32>(line));
            } else if line.starts_with("<u64values") {
                dist_val.extend(numbers::<u64>(line));
            } else if line.starts_with("</distances2>") {
                in_distances = false;
                if dist_idx.len() * dist_idx.len() != dist_val.len() {
                    return Err(format!(
                        "distance matrix has {} indexes but {} values",
                        dist_idx.len(),
                        dist_val.len()
                    ));
                }
                topo.distances = Some((dist_idx.clone(), dist_val.clone()));
            }
        }
    }
    if let Some(node) = current.take() {
        topo.nodes.push(node);
    }
    topo.nodes.sort_by_key(|n| n.os_index);
    Ok(topo)
}

/// Run `lstopo` and parse it. `Ok(None)` means hwloc is not installed.
pub fn hwloc_topology() -> Result<Option<HwlocTopology>, String> {
    let bin = std::env::var("NUMAPERF_LSTOPO").unwrap_or_else(|_| "lstopo-no-graphics".into());
    let out = match Command::new(&bin)
        .args(["--of", "xml", "--whole-system", "--no-io", "-"])
        .output()
    {
        Ok(out) => out,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("running {bin}: {e}")),
    };
    if !out.status.success() {
        return Err(format!(
            "{bin} exited with {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    parse_lstopo_xml(&String::from_utf8_lossy(&out.stdout)).map(Some)
}

/// Compare numaperf's discovered topology with hwloc's. Returns the report
/// lines and the list of mismatches (empty when they agree).
pub fn compare(topo: &Topology, hw: &HwlocTopology) -> (Vec<String>, Vec<String>) {
    let mut report = Vec::new();
    let mut mismatches = Vec::new();

    let ours: BTreeMap<u32, &numaperf::NumaNode> = topo
        .numa_nodes()
        .iter()
        .map(|n| (n.id().as_u32(), n))
        .collect();
    let theirs: BTreeMap<u32, &HwlocNode> = hw.nodes.iter().map(|n| (n.os_index, n)).collect();

    let our_ids: Vec<u32> = ours.keys().copied().collect();
    let their_ids: Vec<u32> = theirs.keys().copied().collect();
    report.push(format!("nodes: numaperf {our_ids:?}, hwloc {their_ids:?}"));
    if our_ids != their_ids {
        mismatches.push(format!(
            "node sets differ: numaperf {our_ids:?} vs hwloc {their_ids:?}"
        ));
    }

    for (id, node) in &ours {
        let Some(h) = theirs.get(id) else { continue };
        let cpus: Vec<u32> = node.cpus().iter().collect();
        let mem_hw = h.local_memory + h.huge_page_bytes;
        report.push(format!(
            "node {id}: cpus numaperf {} / hwloc {}; memory numaperf {:?} / hwloc {} bytes",
            cpus.len(),
            h.cpus.len(),
            node.memory_bytes(),
            mem_hw
        ));
        if cpus != h.cpus {
            mismatches.push(format!(
                "node {id} CPUs differ: numaperf {cpus:?} vs hwloc {:?}",
                h.cpus
            ));
        }
        match node.memory_bytes() {
            Some(m) if m == mem_hw => {}
            Some(m) => mismatches.push(format!(
                "node {id} memory differs: numaperf {m} vs hwloc {mem_hw} (local {} + huge pages {})",
                h.local_memory, h.huge_page_bytes
            )),
            None => report.push(format!("node {id}: numaperf has no memory size (no meminfo)")),
        }
    }

    match &hw.distances {
        None => report.push("distances: hwloc reports no matrix (expected on one node)".into()),
        Some((idx, vals)) => {
            let n = idx.len();
            let mut checked = 0;
            for (i, a) in idx.iter().enumerate() {
                for (j, b) in idx.iter().enumerate() {
                    let want = vals[i * n + j];
                    let got = ours
                        .get(a)
                        .and_then(|node| node.distance_to(numaperf::NodeId::new(*b)));
                    if got.map(u64::from) != Some(want) {
                        mismatches.push(format!(
                            "distance {a}->{b}: numaperf {got:?} vs hwloc {want}"
                        ));
                    }
                    checked += 1;
                }
            }
            report.push(format!("distances: {checked} entries compared ({n}x{n})"));
        }
    }
    (report, mismatches)
}

#[allow(dead_code)] // unused when this file is included by tests/hwloc_crosscheck.rs
fn main() {
    let hw = match hwloc_topology() {
        Ok(Some(hw)) => hw,
        Ok(None) => {
            eprintln!("hwloc not found (install hwloc-nox, or set NUMAPERF_LSTOPO)");
            std::process::exit(2);
        }
        Err(e) => {
            eprintln!("hwloc failed: {e}");
            std::process::exit(1);
        }
    };
    let topo = match Topology::discover() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("numaperf discovery failed: {e}");
            std::process::exit(1);
        }
    };
    let (report, mismatches) = compare(&topo, &hw);
    for line in &report {
        println!("{line}");
    }
    if mismatches.is_empty() {
        println!("numaperf and hwloc agree");
    } else {
        for m in &mismatches {
            println!("MISMATCH: {m}");
        }
        std::process::exit(1);
    }
}
