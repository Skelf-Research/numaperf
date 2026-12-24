# numaperf

[![Crates.io](https://img.shields.io/crates/v/numaperf.svg)](https://crates.io/crates/numaperf)
[![Documentation](https://img.shields.io/badge/docs-GitHub_Pages-blue)](https://skelf-labs.github.io/numaperf/)

**NUMA-first runtime for latency-critical Rust applications.**

## Overview

numaperf is a facade crate that re-exports all public APIs from the numaperf workspace. It provides explicit control over memory placement, thread pinning, and work scheduling on NUMA systems.

## Usage

```toml
[dependencies]
numaperf = "0.1"
```

## Example

```rust,no_run
use numaperf::{Topology, ScopedPin, NumaRegion, MemPolicy, NodeMask, Prefault};

fn main() -> Result<(), numaperf::NumaError> {
    // Discover NUMA topology
    let topo = Topology::discover()?;
    let node = &topo.numa_nodes()[0];
    let node0 = node.id();

    // Pin this thread to node 0's CPUs (restored when `_pin` is dropped)
    let _pin = ScopedPin::pin_current(node.cpus().clone())?;

    // Allocate 1 GB bound to node 0
    let region = NumaRegion::anon(
        1024 * 1024 * 1024,
        MemPolicy::Bind(NodeMask::single(node0)),
        Default::default(),
        Prefault::Touch,
    )?;

    println!("Allocated {} bytes on node {}", region.len(), node0);
    Ok(())
}
```

## Re-exported Crates

| Crate | Purpose |
|-------|---------|
| `numaperf-core` | Core types: NodeId, CpuSet, NodeMask, NumaError |
| `numaperf-topo` | Topology discovery |
| `numaperf-affinity` | Thread pinning |
| `numaperf-mem` | Memory placement |
| `numaperf-sched` | Work scheduling |
| `numaperf-sharded` | Per-node data structures |
| `numaperf-io` | Device locality |
| `numaperf-perf` | Observability |

## Part of numaperf

This is the main entry point for the [numaperf](https://github.com/skelf-labs/numaperf) workspace.

- [Documentation](https://skelf-labs.github.io/numaperf/)
- [GitHub](https://github.com/skelf-labs/numaperf)

## License

Licensed under the [MIT License](../LICENSE).
