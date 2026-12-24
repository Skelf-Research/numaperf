# Claim ledger

Every performance and capability claim in the README and the docs, with its evidence. A claim without a receipt is listed as such; it should either get one or be softened.

**Read this first.** At this commit the repository contains **no benchmark receipts**. CI runs on single-node GitHub runners, so nothing in CI exercises a second NUMA node. The machine the maintainers checked this ledger on is also single-node (`/sys/devices/system/node` has only `node0`), so remote-memory effects cannot be measured there; a receipt needs a multi-socket machine or a multi-node cloud instance ([#3](https://github.com/skelf-labs/numaperf/issues/3), [#38](https://github.com/skelf-labs/numaperf/issues/38)).

## Measured

| Claim | Where | Evidence | Command | Commit | Hardware |
|---|---|---|---|---|---|
| The workspace builds, and its unit and doc tests pass | CI badge | GitHub Actions `CI` workflow runs | `cargo test --workspace` | every push | GitHub `ubuntu-latest`, one NUMA node |

## Not measured (no receipt)

| Claim | Where | Status |
|---|---|---|
| Remote memory access is "2-3x" slower than local | README and `documentation/docs/index.md` (both softened in this change) | No receipt. A common figure in vendor and literature descriptions of multi-socket servers, but it depends heavily on the platform and on whether latency or bandwidth is meant. To be measured by [#3](https://github.com/skelf-labs/numaperf/issues/3). |
| "Typical latency ratio: 1.5-3x" / "typically 1.5-3x" | `documentation/docs/getting-started/system-requirements.md`, `documentation/docs/concepts/numa-basics.md` | No receipt; same status as above. |
| `locality_ratio` values in `numaperf-bench bench` output | `numaperf-bench` JSON/text output | Several are the constant `1.0`, not measurements ([#37](https://github.com/skelf-labs/numaperf/issues/37)). |
| Low overhead for pinning, allocation, task submission and counters | crate docs, `numaperf-bench/benches/` | Criterion benches exist, but no results are committed ([#38](https://github.com/skelf-labs/numaperf/issues/38)). |

## Capability statements and their limits

| Claim | Where | What is actually true at this commit |
|---|---|---|
| "Stop guessing where your data lives and start guaranteeing it"; a bound region is local to its node | README intro and quick start | Only in strict (hard) mode does a failed policy return an error. In the default soft mode a policy that cannot be applied is reported through `NumaRegion::enforcement()`, and one failure path currently crashes ([#22](https://github.com/skelf-labs/numaperf/issues/22)). |
| Quick start compiles | README | True: both READMEs are compiled as `no_run` doctests by `cargo test --workspace` in CI (`numaperf/src/lib.rs`; [#1](https://github.com/skelf-labs/numaperf/issues/1)). |
| Linux aarch64: full support | README platform table | Not built or tested in CI. Now marked "intended to be full". |
| Topology-aware scheduling with distance-ordered stealing | README features | Implemented, but never run in CI on more than one node ([#23](https://github.com/skelf-labs/numaperf/issues/23), [#39](https://github.com/skelf-labs/numaperf/issues/39)); breaks on node-ID gaps ([#25](https://github.com/skelf-labs/numaperf/issues/25)) and CPU-less nodes ([#26](https://github.com/skelf-labs/numaperf/issues/26)). |
| Hard mode needs `CAP_SYS_ADMIN` (memory) and `CAP_SYS_NICE` (affinity) | `docs/hard-mode.md`, `docs/kernel-requirements.md`, `numaperf-bench info` | The kernel does not require these for `mbind(MPOL_BIND)` or `sched_setaffinity` on your own process; container seccomp profiles are the usual blocker ([#33](https://github.com/skelf-labs/numaperf/issues/33)). |
| `ShardedCounter` is lock-free | README features | True: per-node `AtomicU64` shards (`numaperf-sharded/src/counter.rs`). |
| Device locality for NICs and NVMe | README features | True for NVMe and PCI NICs; SATA/SAS disks always report no node ([#35](https://github.com/skelf-labs/numaperf/issues/35)). |
