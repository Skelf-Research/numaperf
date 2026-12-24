# Using numaperf with Tokio and Rayon

Most latency-sensitive Rust services already run on Tokio, and most data-parallel
code on Rayon. Neither knows about NUMA, so you do not have to move to
`NumaExecutor` to get locality: both let you run code when a worker thread
starts, and that is where numaperf pins it.

The pattern is the same for both:

1. Discover the topology once with `Topology::discover()`.
2. Build **one runtime or pool per node**, sized to the node's CPUs.
3. In the thread-start hook, call `numaperf::set_affinity(&node_cpus)`. A hook
   cannot hold a `ScopedPin` guard, so it pins the thread for its whole life.
4. Give each node its data in node-local memory (`NumaRegion` with
   `MemPolicy::bind_single(node)`), and send work for that data to that node's
   runtime or pool.

Two runnable examples do exactly this:

```bash
cargo run -p numaperf --example tokio_per_node
cargo run -p numaperf --example rayon_per_node
```

Tokio and Rayon are dev-dependencies of the `numaperf` crate, used only by these
examples. The library itself does not depend on either.

## Tokio: one runtime per node

```rust
use numaperf::{set_affinity, MemPolicy, NumaRegion, Prefault, Topology};

let topo = Topology::discover()?;
for node in topo.numa_nodes() {
    let cpus = node.cpus().clone();
    let hook_cpus = cpus.clone();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(cpus.count().max(1))
        .on_thread_start(move || {
            // Best effort: on platforms without affinity this returns an error.
            let _ = set_affinity(&hook_cpus);
        })
        .build()?;
    let shard = NumaRegion::anon(
        1 << 20, MemPolicy::bind_single(node.id()), Default::default(), Prefault::Touch,
    )?;
    // Move `shard` into a task on `runtime` that owns it, and route requests
    // for keys in this shard to that task (see the example).
}
```

In [`tokio_per_node.rs`](https://github.com/skelf-labs/numaperf/blob/main/numaperf/examples/tokio_per_node.rs)
each node's shard of a counter table has one owner task on that node's runtime,
so it needs no lock (`NumaRegion` is `Send` but not `Sync`). A small front-end
runtime, standing in for an accept loop, sends each request over a channel to
the node that owns its key and awaits the reply. Each reply records whether the
thread that served it was restricted to the node's CPUs, and the example prints
how many were.

Things to decide in a real service:

- **Where the front end runs.** Accepting connections on any core and handing off
  to the owning node costs one cross-node message per request. If a connection's
  requests all hit one shard, accept on that node instead (one listener per
  node with `SO_REUSEPORT`, steered by the NIC's queue affinity).
- **How keys map to nodes.** The example uses `key % nodes`. Use your shard map.
- **Blocking work.** `spawn_blocking` threads are started by the same runtime and
  run the same `on_thread_start` hook, so they are pinned to the node too.

## Rayon: one pool per node

```rust
use numaperf::{set_affinity, Topology};
use rayon::prelude::*;

let topo = Topology::discover()?;
let pools: Vec<_> = topo.numa_nodes().iter().map(|node| {
    let cpus = node.cpus().clone();
    rayon::ThreadPoolBuilder::new()
        .num_threads(cpus.count().max(1))
        .start_handler(move |_| { let _ = set_affinity(&cpus); })
        .build()
}).collect::<Result<_, _>>()?;

// Run node 0's part of the job on node 0's pool:
let sum: u64 = pools[0].install(|| node0_slice.par_iter().map(|&b| b as u64).sum());
```

In [`rayon_per_node.rs`](https://github.com/skelf-labs/numaperf/blob/main/numaperf/examples/rayon_per_node.rs)
each node's slice of the data is a `NumaRegion` bound to the node and first
written by that node's own pool, so its pages land on the node even where the
binding is only best effort. Every node then reduces its own slice on its own
pool, all nodes at once (one `std::thread::scope` thread per node calls
`pool.install`). Rayon's global pool is left alone, so code that uses it keeps
working.

## Single-node machines, macOS and Windows

Both examples run everywhere:

- On a **single-node** machine (most laptops and CI runners) they build one
  runtime or pool and say so. There is no remote memory to avoid, so expect no
  speed-up there.
- Where thread affinity is **not supported** (macOS, Windows),
  `set_affinity` returns an error. The examples count those failures, run
  unpinned and print that they did, instead of stopping.

Check a multi-node machine's layout with `numactl --hardware` or
`cargo run -p numaperf --example basic_topology` before you size the pools.

## What these examples do not show

- They do not measure a speed-up. Whether one runtime per node beats one big
  runtime depends on how much of your work touches node-local data; measure your
  own service, with and without pinning.
- They do not steal work across nodes. If one node's queue backs up, its work
  waits. `NumaExecutor` (see [Work Scheduling](work-scheduling.md)) has
  configurable stealing if you need it.
