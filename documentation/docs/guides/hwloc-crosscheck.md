# Cross-checking topology against hwloc

[hwloc](https://www.open-mpi.org/projects/hwloc/) is the topology library most
HPC and MPI software already trusts (`lstopo`, `hwloc-bind`, Open MPI, Slurm).
If you are deciding whether to rely on numaperf's discovery, the quickest test
is to ask both and compare. numaperf ships that comparison as an example and as
an integration test.

```bash
sudo apt-get install hwloc-nox            # or: dnf install hwloc, brew install hwloc
cargo run -p numaperf --example hwloc_compare
```

On a single-node machine the output looks like this:

```text
nodes: numaperf [0], hwloc [0]
node 0: cpus numaperf 24 / hwloc 24; memory numaperf Some(67146956800) / hwloc 67146956800 bytes
distances: hwloc reports no matrix (expected on one node)
numaperf and hwloc agree
```

The example exits with status 1 and prints `MISMATCH:` lines if the two
disagree, and with status 2 if hwloc is not installed. Set `NUMAPERF_LSTOPO`
to point at a different `lstopo` binary.

## What is compared

The example runs `lstopo-no-graphics --of xml --whole-system --no-io -`
(hwloc 2.x) and checks, against `Topology::discover()`:

| Check | numaperf | hwloc |
|---|---|---|
| NUMA node IDs | `node.id()` (Linux `nodeN` numbering) | `os_index` of each `NUMANode` object |
| CPUs per node | `node.cpus()` | the node's `cpuset` bitmap |
| Memory per node | `node.memory_bytes()` (the node's `MemTotal`) | `local_memory` plus the node's huge pages (hwloc counts huge pages separately) |
| Distance matrix | `node.distance_to(other)` | the `NUMANode` `distances2` matrix, when present |

`--whole-system` makes hwloc include CPUs outside the current cgroup or
affinity mask, because numaperf's discovery reads the whole node from sysfs.
hwloc does not report a distance matrix for a single node, so distances are
only compared on multi-node machines.

## In tests and CI

`numaperf/tests/hwloc_crosscheck.rs` includes the same code. Its parser tests
(a two-node, 64-CPU hwloc document with huge pages and a latency matrix) always
run. `live_topology_matches_hwloc` compares the real machine and skips, with a
message, when hwloc is missing; set `NUMAPERF_REQUIRE_HWLOC=1` to make a
missing hwloc a failure:

```bash
NUMAPERF_REQUIRE_HWLOC=1 cargo test -p numaperf --test hwloc_crosscheck -- --nocapture
```

CI installs `hwloc-nox` and runs both the test and the example on every push.
The hosted runners have a single NUMA node, so CI checks node IDs, CPUs and
memory but not distances; a multi-node run is still open
([#39](https://github.com/skelf-labs/numaperf/issues/39),
[#40](https://github.com/skelf-labs/numaperf/issues/40)). If you have a
multi-socket machine, running the example there and reporting the output in an
issue is a useful contribution.
