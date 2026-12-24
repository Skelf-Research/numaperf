//! Cross-check `Topology::discover()` against hwloc (`lstopo --of xml`).
//!
//! The parser tests always run. `live_topology_matches_hwloc` compares the
//! machine's topology with hwloc's and skips, with a message, when hwloc is
//! not installed; set `NUMAPERF_REQUIRE_HWLOC=1` (as CI does) to make a
//! missing hwloc a failure instead.

#[allow(dead_code)]
#[path = "../examples/hwloc_compare.rs"]
mod hwloc_compare;

use hwloc_compare::{compare, hwloc_topology, parse_hwloc_bitmap, parse_lstopo_xml};
use numaperf::{CpuSet, Topology};

/// Shaped like hwloc 2.x output for a 2-socket machine with 64 PUs, huge
/// pages on node 1 and an OS-provided latency matrix. Trimmed to the parts
/// the parser reads.
const TWO_NODE_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE topology SYSTEM "hwloc2.dtd">
<topology version="2.0">
  <object type="Machine" os_index="0" cpuset="0xffffffff,0xffffffff" complete_cpuset="0xffffffff,0xffffffff" nodeset="0x00000003" gp_index="1">
    <object type="Package" os_index="0" cpuset="0x0000ffff,0x0000ffff" nodeset="0x00000001" gp_index="2">
      <object type="NUMANode" os_index="0" cpuset="0x0000ffff,0x0000ffff" complete_cpuset="0x0000ffff,0x0000ffff" nodeset="0x00000001" gp_index="3" local_memory="1000">
        <page_type size="4096" count="1"/>
        <page_type size="2097152" count="0"/>
      </object>
      <object type="L3Cache" os_index="0" cpuset="0x0000ffff,0x0000ffff" gp_index="4" cache_size="31457280"/>
    </object>
    <object type="Package" os_index="1" cpuset="0xffff0000,0xffff0000" nodeset="0x00000002" gp_index="5">
      <object type="NUMANode" os_index="1" cpuset="0xffff0000,0xffff0000" complete_cpuset="0xffff0000,0xffff0000" nodeset="0x00000002" gp_index="6" local_memory="5000">
        <page_type size="4096" count="1"/>
        <page_type size="2097152" count="2"/>
        <page_type size="1073741824" count="1"/>
      </object>
    </object>
  </object>
  <distances2 type="NUMANode" nbobjs="2" kind="5" name="NUMALatency" indexing="os">
    <indexes length="4">0 1 </indexes>
    <u64values length="12">10 21 21 10 </u64values>
  </distances2>
</topology>
"#;

#[test]
fn bitmap_words_are_most_significant_first() {
    assert_eq!(parse_hwloc_bitmap("0x00000005").unwrap(), vec![0, 2]);
    assert_eq!(
        parse_hwloc_bitmap("0x00000001,0x00000000").unwrap(),
        vec![32]
    );
    let all: Vec<u32> = (0..24).collect();
    assert_eq!(parse_hwloc_bitmap("0x00ffffff").unwrap(), all);
    assert!(parse_hwloc_bitmap("0xzz").is_err());
}

#[test]
fn parses_two_nodes_huge_pages_and_distances() {
    let hw = parse_lstopo_xml(TWO_NODE_XML).unwrap();
    assert_eq!(hw.nodes.len(), 2);
    let n0 = &hw.nodes[0];
    let n1 = &hw.nodes[1];
    assert_eq!(n0.os_index, 0);
    let want0: Vec<u32> = (0..16).chain(32..48).collect();
    assert_eq!(n0.cpus, want0);
    let want1: Vec<u32> = (16..32).chain(48..64).collect();
    assert_eq!(n1.cpus, want1);
    assert_eq!(n0.local_memory, 1000);
    assert_eq!(n0.huge_page_bytes, 0);
    assert_eq!(n1.huge_page_bytes, 2 * 2_097_152 + 1_073_741_824);
    assert_eq!(hw.distances, Some((vec![0, 1], vec![10, 21, 21, 10])));
}

#[test]
fn compare_reports_mismatches() {
    let hw = parse_lstopo_xml(TWO_NODE_XML).unwrap();
    let topo = Topology::single_node(CpuSet::parse("0-15").unwrap());
    let (_report, mismatches) = compare(&topo, &hw);
    assert!(
        mismatches.iter().any(|m| m.contains("node sets differ")),
        "{mismatches:?}"
    );
    assert!(
        mismatches.iter().any(|m| m.contains("node 0 CPUs differ")),
        "{mismatches:?}"
    );
    assert!(
        mismatches.iter().any(|m| m.contains("distance 0->1")),
        "{mismatches:?}"
    );
}

#[test]
fn live_topology_matches_hwloc() {
    let required = std::env::var("NUMAPERF_REQUIRE_HWLOC").as_deref() == Ok("1");
    let hw = match hwloc_topology().expect("lstopo ran but failed") {
        Some(hw) => hw,
        None if required => panic!("NUMAPERF_REQUIRE_HWLOC=1 but lstopo-no-graphics was not found"),
        None => {
            eprintln!("skipped: hwloc not installed (apt-get install hwloc-nox)");
            return;
        }
    };
    let topo = match Topology::discover() {
        Ok(t) => t,
        Err(e) if !required => {
            eprintln!("skipped: numaperf discovery unavailable here: {e}");
            return;
        }
        Err(e) => panic!("numaperf discovery failed: {e}"),
    };
    let (report, mismatches) = compare(&topo, &hw);
    for line in &report {
        eprintln!("{line}");
    }
    assert!(
        mismatches.is_empty(),
        "numaperf and hwloc disagree: {mismatches:#?}"
    );
}
