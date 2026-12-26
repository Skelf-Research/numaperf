# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `CpuSet` implements `FromStr`; parse error cases are covered by tests (#17)

## [0.2.1] - 2026-12-24

### Added

- hwloc cross-check: `cargo run -p numaperf --example hwloc_compare` compares `Topology::discover()` with hwloc's `lstopo --of xml` (node IDs, CPUs per node, memory per node with huge pages, and the distance matrix when hwloc reports one) and exits non-zero on a mismatch. `numaperf/tests/hwloc_crosscheck.rs` runs the same code (parser tests on a two-node hwloc document always; the live comparison skips without hwloc unless `NUMAPERF_REQUIRE_HWLOC=1`), a new CI job installs `hwloc-nox` and runs both, and the guide is `documentation/docs/guides/hwloc-crosscheck.md`. The hosted runner has one NUMA node, so CI does not compare distances.
- `CITATION.cff` for v0.2.0 (validated with `cffconvert --validate`), and a "More from Skelf Labs" section linking the other Skelf Labs projects at the end of the README and the documentation home page (it replaces the README's one-line "Related projects" entry).

### Changed

- The documentation home page states the licence correctly as MIT (it said MIT and Apache 2.0; the crates and `LICENSE` are MIT only).
- The documentation site is published to GitHub Pages at https://skelf-labs.github.io/numaperf/ by `.github/workflows/docs.yml`, which runs `mkdocs build --strict` on every pull request and deploys from `main` (MkDocs versions are hash-pinned in `documentation/requirements-lock.txt`). The READMEs, `documentation` in `Cargo.toml` and `site_url` point there instead of the old documentation host. The README links the integrations and the contributor track near the top.
- The documentation's Changelog page was a placeholder from before 0.1.0 ("0.1.0 - 2024-XX-XX", links to a nonexistent repository); it now points to this file and lists the real versions.

### Fixed

- The README quick start compiles: it pins with `ScopedPin::pin_current(node.cpus().clone())` instead of the nonexistent `ScopedPin::to_node`, and the workspace and crate READMEs are now compiled as `no_run` doctests by `cargo test`, so the snippet cannot drift from the API again (#1).

## [0.2.0] - 2026-12-24

### Changed

- Documentation site: sidebar navigation and corrected links to the project pages.
- The project is now maintained by Skelf Labs: repository links point to `github.com/skelf-labs/numaperf`, the licence names the Skelf Labs contributors, and security and conduct reports go through GitHub private reporting instead of email.
- README: the remote-memory latency figure is marked as unmeasured, and the platform table says what CI actually tests.
- Dependency requirements: `thiserror` 2.0.21 and `criterion` 0.8.2 (#10); CI uses a newer `actions/checkout` (#11).

### Added

- Tokio and Rayon integration examples: `tokio_per_node` and `rayon_per_node` build one runtime or pool per NUMA node, pin its threads in the thread-start hook and keep each node's data in node-local memory, with a guide, "Using numaperf with Tokio and Rayon"; `numaperf::set_affinity` is now re-exported for such hooks (#2).
- `CLAIMS.md`, a ledger of every performance and capability claim with its evidence, and a "What doesn't work yet" section in the README.

### Fixed

- `NumaRegion::anon_with_mode` (and so `NumaRegion::anon`) in soft mode no longer unmaps the region when `mbind` fails; the region keeps its mapping (with `EnforcementLevel::None`) and unmaps it once on drop (#22, [#20](https://github.com/skelf-labs/numaperf/pull/20)).

## [0.1.0] - 2026-05-09

### Added

- **C API** (`numaperf-c` crate): Stable C FFI bindings for NUMA topology discovery, thread affinity, and memory placement. The C API is built as both a shared library (`cdylib`) and a static library (`staticlib`), with C headers generated via `cbindgen`.
  - Topology: `npa_topology_discover()`, `npa_topology_free()`, `npa_topology_node_count()`, `npa_topology_cpu_count()`, `npa_topology_node_id()`, `npa_topology_node_cpu_count()`, `npa_topology_node_cpus()`, `npa_topology_node_distance()`, `npa_topology_node_memory_bytes()`, `npa_topology_node_for_cpu()`.
  - CPU set helpers: `npa_cpuset_new()`, `npa_cpuset_add()`, `npa_cpuset_remove()`, `npa_cpuset_contains()`, `npa_cpuset_count()`, `npa_cpuset_single()`.
  - Node mask helpers: `npa_nodemask_new()`, `npa_nodemask_add()`, `npa_nodemask_remove()`, `npa_nodemask_contains()`, `npa_nodemask_count()`, `npa_nodemask_single()`.
  - Affinity: `npa_pin_thread()`, `npa_get_affinity()`, `npa_set_affinity()`.
  - Memory: `npa_region_alloc()`, `npa_region_free()`, `npa_region_ptr()`, `npa_region_len()`, `npa_region_policy_name()`.
  - Error handling: `npa_error_string()`, `npa_last_error()`.
- Core Rust API: Topology discovery, thread pinning (`ScopedPin`), NUMA memory placement (`NumaRegion`), work scheduling (`NumaExecutor`), sharded data structures (`NumaSharded`, `ShardedCounter`), device locality (`DeviceMap`), and observability (`StatsCollector`, `LocalityReport`).
- Hard mode enforcement: strict vs soft mode for guaranteed NUMA placement.
- Platform support: full support on Linux x86_64 and aarch64; graceful degradation on single-socket systems and non-Linux platforms.

[Unreleased]: https://github.com/skelf-labs/numaperf/compare/v0.2.1...HEAD
[0.2.1]: https://github.com/skelf-labs/numaperf/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/skelf-labs/numaperf/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/skelf-labs/numaperf/releases/tag/v0.1.0
