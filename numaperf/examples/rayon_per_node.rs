//! One Rayon thread pool per NUMA node, its threads pinned with numaperf.
//!
//! Rayon's global pool spreads work over every CPU, so a parallel loop over
//! memory on one node makes most threads read remote memory. This example
//! builds one `ThreadPool` per node, pins each pool's threads to the node's
//! CPUs in `start_handler`, puts each node's slice of the data in node-local
//! memory (`NumaRegion` bound to the node), and runs every node's parallel
//! reduction on that node's pool, all nodes at once.
//!
//! On a single-node machine there is one pool and the example says so; on
//! platforms without thread affinity (macOS, Windows) it runs unpinned and
//! reports that instead of failing.
//!
//! Run with: cargo run -p numaperf --example rayon_per_node

use numaperf::{set_affinity, MemPolicy, NodeId, NumaError, NumaRegion, Prefault, Topology};
use rayon::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Bytes of data per node.
const BYTES_PER_NODE: usize = 64 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;

struct NodePool {
    node: NodeId,
    pool: rayon::ThreadPool,
    data: NumaRegion,
    pinned: Arc<AtomicUsize>,
    pin_failed: Arc<AtomicUsize>,
}

fn build_node_pool(node: NodeId, cpus: &numaperf::CpuSet) -> Result<NodePool, NumaError> {
    let pinned = Arc::new(AtomicUsize::new(0));
    let pin_failed = Arc::new(AtomicUsize::new(0));
    let (hook_cpus, ok, failed) = (cpus.clone(), Arc::clone(&pinned), Arc::clone(&pin_failed));

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(cpus.count().max(1))
        .thread_name(move |i| format!("node{}-rayon-{i}", node.as_u32()))
        // Pin for the thread's whole life; a start handler cannot hold a `ScopedPin` guard.
        .start_handler(move |_| match set_affinity(&hook_cpus) {
            Ok(()) => {
                ok.fetch_add(1, Ordering::Relaxed);
            }
            Err(_) => {
                failed.fetch_add(1, Ordering::Relaxed);
            }
        })
        .build()
        .map_err(|e| NumaError::invalid_argument(e.to_string()))?;

    let mut data = NumaRegion::anon(
        BYTES_PER_NODE,
        MemPolicy::bind_single(node),
        Default::default(),
        Prefault::None,
    )?;
    // First touch from the node's own pool, so pages land on the node even where
    // the binding is only best effort (soft mode).
    pool.install(|| {
        data.as_mut_slice()
            .par_chunks_mut(CHUNK)
            .enumerate()
            .for_each(|(i, chunk)| chunk.fill((i % 251) as u8));
    });

    Ok(NodePool {
        node,
        pool,
        data,
        pinned,
        pin_failed,
    })
}

fn expected_sum() -> u64 {
    (0..BYTES_PER_NODE / CHUNK)
        .map(|i| (i % 251) as u64 * CHUNK as u64)
        .sum()
}

fn main() -> Result<(), NumaError> {
    println!("=== numaperf: one Rayon pool per NUMA node ===\n");

    let topo = Topology::discover()?;
    if topo.is_single_node() {
        println!("Single NUMA node: one pool, so there is no remote memory to avoid.");
        println!("On a multi-node machine the same code builds one pool per node.\n");
    }

    let pools: Vec<NodePool> = topo
        .numa_nodes()
        .iter()
        .map(|n| build_node_pool(n.id(), n.cpus()))
        .collect::<Result<_, _>>()?;

    // Every node reduces its own slice on its own pool, all nodes at once.
    let start = Instant::now();
    let sums: Vec<u64> = std::thread::scope(|s| {
        let handles: Vec<_> = pools
            .iter()
            .map(|p| {
                // Borrow the slice here: `NumaRegion` is `Send` but not `Sync`, a `&[u8]` is both.
                let (slice, pool) = (p.data.as_slice(), &p.pool);
                s.spawn(move || {
                    pool.install(|| {
                        slice
                            .par_chunks(CHUNK)
                            .map(|c| c.iter().map(|&b| b as u64).sum::<u64>())
                            .sum()
                    })
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let elapsed = start.elapsed();

    println!(
        "{:<6} {:>8} {:>8} {:>14} {:>16}",
        "node", "threads", "pinned", "pin failures", "sum"
    );
    for (p, sum) in pools.iter().zip(&sums) {
        println!(
            "{:<6} {:>8} {:>8} {:>14} {:>16}",
            p.node.as_u32(),
            p.pool.current_num_threads(),
            p.pinned.load(Ordering::Relaxed),
            p.pin_failed.load(Ordering::Relaxed),
            sum
        );
    }
    let mb = (BYTES_PER_NODE * pools.len()) as f64 / (1024.0 * 1024.0);
    println!(
        "\nReduced {mb:.0} MB on {} node pool(s) in {elapsed:.2?}.",
        pools.len()
    );
    if pools
        .iter()
        .any(|p| p.pin_failed.load(Ordering::Relaxed) > 0)
    {
        println!("Thread affinity is not available here, so the pools ran unpinned.");
    }
    let want = expected_sum();
    assert!(sums.iter().all(|&s| s == want), "a node's sum is wrong");
    Ok(())
}
