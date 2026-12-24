# numaperf

[![Crates.io](https://img.shields.io/crates/v/numaperf.svg)](https://crates.io/crates/numaperf)
[![Documentation](https://img.shields.io/badge/docs-GitHub_Pages-blue)](https://skelf-labs.github.io/numaperf/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://github.com/skelf-labs/numaperf/blob/main/LICENSE)
[![CI](https://github.com/skelf-labs/numaperf/actions/workflows/ci.yml/badge.svg)](https://github.com/skelf-labs/numaperf/actions)
[![Release](https://img.shields.io/github/v/release/skelf-labs/numaperf)](https://github.com/skelf-labs/numaperf/releases/latest)
[![MSRV](https://img.shields.io/badge/MSRV-1.70-blue.svg)](https://github.com/skelf-labs/numaperf)

**NUMA-first runtime for latency-critical Rust applications.**

numaperf gives you explicit control over memory placement, thread pinning, and work scheduling on NUMA systems. Stop guessing where your data lives and start guaranteeing it.

<p align="center">
  <a href="https://skelf-labs.github.io/numaperf/"><b>Documentation</b></a> •
  <a href="#what-doesnt-work-yet">What doesn't work yet</a> •
  <a href="CLAIMS.md">Claims</a> •
  <a href="https://github.com/skelf-labs">Skelf Labs</a>
</p>

**Integrations:** [Tokio and Rayon](documentation/docs/guides/tokio-and-rayon.md) (one runtime or thread pool per NUMA node, with [examples](numaperf/examples)) · [hwloc cross-check](documentation/docs/guides/hwloc-crosscheck.md) (`lstopo` vs `Topology::discover()`, run in CI) · criterion benches ([`numaperf-bench`](numaperf-bench); compiled in CI, no receipts yet) · C API ([`numaperf-c`](numaperf-c)). **Contribute:** [systems performance engineer track](https://github.com/orgs/skelf-labs/discussions/21) · [good first issues](https://github.com/skelf-labs/numaperf/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) · [all tracks](https://github.com/orgs/skelf-labs/discussions/26)

## Why numaperf?

On multi-socket servers, memory attached to another socket is slower to reach than local memory, and how much slower depends on the machine. We have not measured it yet: the "2-3x" figure this README used to quote has no receipt ([CLAIMS.md](CLAIMS.md), [#3](https://github.com/skelf-labs/numaperf/issues/3)). Most applications ignore placement, which makes their performance depend on where the scheduler and first-touch happened to put things. numaperf makes NUMA a first-class concern:

| Approach | Limitation |
|----------|------------|
| **First-touch policy** | Fragile. Initialization order determines placement. Refactoring breaks locality. |
| **numactl / libnuma** | Process-level only. No per-region control, C API, no runtime observability. |
| **NUMA-aware allocators** | Good for small objects, but doesn't address large buffers, scheduling, or cross-node traffic. |
| **numaperf** | Explicit per-region placement, topology-aware scheduling, cross-node observability, hard-mode enforcement. |

## Quick Start

```bash
cargo add numaperf
```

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

    // Bound to node 0 if the policy was applied: check region.enforcement()
    println!("Allocated {} bytes on node {}", region.len(), node0);
    Ok(())
}
```

## Features

- **Topology Discovery** - Query NUMA nodes, CPUs, and inter-node distances at runtime
- **Thread Pinning** - RAII-based CPU affinity with `ScopedPin`
- **Memory Placement** - Explicit policies: Bind, Preferred, Interleave, Local
- **Work Scheduling** - `NumaExecutor` with per-node worker pools and configurable work stealing
- **Sharded Data** - `NumaSharded<T>` for per-node data structures, `ShardedCounter` for lock-free counting
- **Device Locality** - Map NICs and NVMe devices to their NUMA nodes
- **Observability** - Track locality ratios, generate health reports, identify cross-node traffic
- **Hard Mode** - Strict enforcement when you need guarantees, graceful degradation when you don't

## Use Cases

**Database Engines** - Pin buffer pools to specific nodes, schedule queries on data-local workers

**Network Processing** - Allocate packet buffers on the NIC's local node, process without cross-node copies

**Scientific Computing** - Partition large arrays across nodes, compute with guaranteed locality

**Trading Systems** - Eliminate latency variance from NUMA effects with strict pinning and placement

## Documentation

- [**Getting Started**](https://skelf-labs.github.io/numaperf/getting-started/quickstart/) - 5-minute tutorial
- [**Guides**](https://skelf-labs.github.io/numaperf/guides/topology-discovery/) - How-to guides for common tasks
- [**API Reference**](https://skelf-labs.github.io/numaperf/api/overview/) - Complete API documentation
- [**Examples**](https://skelf-labs.github.io/numaperf/examples/basic-topology/) - Annotated code examples

## Crate Structure

numaperf is organized as a workspace. Use the `numaperf` facade crate for everything, or pick individual crates:

| Crate | Purpose |
|-------|---------|
| `numaperf` | Facade - re-exports all public APIs |
| `numaperf-topo` | Topology discovery |
| `numaperf-affinity` | Thread pinning |
| `numaperf-mem` | Memory placement |
| `numaperf-sched` | Work scheduling |
| `numaperf-sharded` | Per-node data structures |
| `numaperf-io` | Device locality |
| `numaperf-perf` | Observability |

## Platform Support

| Platform | Support | Tested in CI |
|----------|---------|--------------|
| Linux x86_64 | Full | Yes, on single-node GitHub runners only |
| Linux aarch64 | Intended to be full | No |
| macOS | Graceful degradation (no NUMA hardware) | No |

## What doesn't work yet

numaperf 0.2 builds and its tests pass, but it has not been run in CI on a multi-node machine, and reading the code turned up the problems below. Each one links its issue.

- **No performance number in this repository is measured yet.** There is no benchmark receipt for remote-vs-local latency, bandwidth or numaperf's own overheads ([#3](https://github.com/skelf-labs/numaperf/issues/3), [#38](https://github.com/skelf-labs/numaperf/issues/38)); `numaperf-bench` reports `locality_ratio: 1.0` as a constant rather than measuring it ([#37](https://github.com/skelf-labs/numaperf/issues/37)), and its `--threads` flag is ignored ([#14](https://github.com/skelf-labs/numaperf/issues/14)).
- **Multi-node code paths are untested.** CI runners have one NUMA node, so distance-ordered stealing, node-ID gaps and memory-only nodes never run there ([#23](https://github.com/skelf-labs/numaperf/issues/23), [#39](https://github.com/skelf-labs/numaperf/issues/39), [#40](https://github.com/skelf-labs/numaperf/issues/40)).
- **Node IDs with gaps break things.** Distances are wrong ([#12](https://github.com/skelf-labs/numaperf/issues/12)) and `NumaExecutor` workers panic ([#25](https://github.com/skelf-labs/numaperf/issues/25)). Node 63 is dropped from memory policies ([#13](https://github.com/skelf-labs/numaperf/issues/13)).
- **CPU-less (memory-only) nodes** get an unpinned executor worker, and strict mode fails to build ([#26](https://github.com/skelf-labs/numaperf/issues/26)).
- **Scheduler gaps:** `submit()` always queues on node 0 ([#28](https://github.com/skelf-labs/numaperf/issues/28)), `shutdown_timeout` ignores its timeout ([#27](https://github.com/skelf-labs/numaperf/issues/27)), and idle workers poll every 100 µs instead of being woken ([#29](https://github.com/skelf-labs/numaperf/issues/29)).
- **Memory placement gaps:** `Prefault::ParallelTouch` does not pin its threads, so `Local` regions can scatter ([#31](https://github.com/skelf-labs/numaperf/issues/31)); explicit huge-page regions that are not a whole number of huge pages fail to unmap ([#32](https://github.com/skelf-labs/numaperf/issues/32)).
- **Hard-mode detection asks for the wrong capabilities** (`CAP_SYS_ADMIN`/`CAP_SYS_NICE`, which `mbind` and `sched_setaffinity` do not need), so it reports hard mode as unavailable on machines where it works ([#33](https://github.com/skelf-labs/numaperf/issues/33)).
- **The fallback topology is wrong in containers** with a restricted cpuset ([#15](https://github.com/skelf-labs/numaperf/issues/15)).

## License

MIT, copyright the Skelf Labs contributors; see [LICENSE](LICENSE).

## Contributing

Contributions are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md); issues labelled
[good first issue](https://github.com/skelf-labs/numaperf/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)
are scoped for a first PR and none of them need a multi-socket machine. Systems-performance work across
Skelf Labs is collected under the
[`track: systems-perf`](https://github.com/search?q=org%3Askelf-labs+label%3A%22track%3A+systems-perf%22+is%3Aopen&type=issues) label.

For help, open a [GitHub issue](https://github.com/skelf-labs/numaperf/issues). Report security problems privately through
[GitHub private reporting](https://github.com/skelf-labs/numaperf/security/advisories/new) (see [SECURITY.md](SECURITY.md)).

## Links

📚 [Documentation](https://skelf-labs.github.io/numaperf/) · 🦀 [API docs on docs.rs](https://docs.rs/numaperf) · 🔬 [More Skelf Labs projects](https://github.com/skelf-labs)

## More from Skelf Labs

- [obuka](https://github.com/skelf-labs/obuka) ([docs](https://skelf-labs.github.io/obuka/)): a communication and precision layer for large-scale training: topology-aware collectives, gradient overlap, unified FP8.
- [smid](https://github.com/skelf-labs/smid) ([docs](https://skelf-labs.github.io/smid/)): compiles one fixed LLM deployment into an immutable .smid bundle and measures it against tuned vLLM.
- [gpuabi](https://github.com/skelf-labs/gpuabi) ([docs](https://skelf-labs.github.io/gpuabi/)): a small, versioned C++ interface between LLM serving front-ends and a GPU-resident inference loop (pre-alpha).
- [gpuemu](https://github.com/skelf-labs/gpuemu) ([docs](https://skelf-labs.github.io/gpuemu/)): a GPU-less correctness oracle that catches silently-wrong deep-learning kernels before production.
- Questions, ideas and show-and-tell: [Skelf Labs discussions](https://github.com/orgs/skelf-labs/discussions)

---

<p align="center"><sub>A public release from <a href="https://github.com/skelf-labs">Skelf Labs</a>, an open-research AI lab based in Scotland.</sub></p>
