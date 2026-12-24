//! One Tokio runtime per NUMA node, its worker threads pinned with numaperf.
//!
//! Tokio does not know about NUMA, but its runtime builder has a thread-start
//! hook. This example builds one multi-threaded runtime per node, pins every
//! worker thread of that runtime to the node's CPUs in the hook, and gives each
//! node a shard of a counter table in node-local memory (`NumaRegion` bound to
//! the node). A front-end runtime routes each request to the node that owns its
//! key, the usual way to keep a sharded service's data next to the threads that
//! touch it.
//!
//! On a single-node machine there is one runtime and the example says so; on
//! platforms without thread affinity (macOS, Windows) it runs unpinned and
//! reports that instead of failing.
//!
//! Run with: cargo run -p numaperf --example tokio_per_node

use numaperf::{
    get_affinity, set_affinity, CpuSet, MemPolicy, NodeId, NumaError, NumaRegion, Prefault,
    Topology,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

/// Counter slots per node shard (one u64 each).
const SLOTS_PER_NODE: usize = 4096;
const REQUESTS: u64 = 20_000;

/// A request for the shard that owns `key`: add one to its counter.
struct Increment {
    key: u64,
    reply: oneshot::Sender<Reply>,
}

struct Reply {
    value: u64,
    /// Whether the thread that served the request was restricted to the node's CPUs.
    on_node: bool,
}

/// One node's runtime, the channel into its shard owner, and pinning counts.
struct NodeRuntime {
    node: NodeId,
    runtime: tokio::runtime::Runtime,
    requests: mpsc::Sender<Increment>,
    pinned: Arc<AtomicUsize>,
    pin_failed: Arc<AtomicUsize>,
}

fn build_node_runtime(node: NodeId, cpus: CpuSet) -> Result<NodeRuntime, NumaError> {
    let pinned = Arc::new(AtomicUsize::new(0));
    let pin_failed = Arc::new(AtomicUsize::new(0));
    let (hook_cpus, ok, failed) = (cpus.clone(), Arc::clone(&pinned), Arc::clone(&pin_failed));

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(cpus.count().max(1))
        .thread_name(format!("node{}-worker", node.as_u32()))
        // The hook cannot hold a `ScopedPin` guard, so it pins for the thread's whole life.
        .on_thread_start(move || match set_affinity(&hook_cpus) {
            Ok(()) => {
                ok.fetch_add(1, Ordering::Relaxed);
            }
            Err(_) => {
                failed.fetch_add(1, Ordering::Relaxed);
            }
        })
        .build()
        .map_err(NumaError::from)?;

    // The node's shard lives in memory bound to the node. `Prefault::Touch` faults the
    // pages in now; in soft mode the allocation succeeds even where binding is unsupported.
    let mut shard = NumaRegion::anon(
        SLOTS_PER_NODE * 8,
        MemPolicy::bind_single(node),
        Default::default(),
        Prefault::Touch,
    )?;

    // The shard has one owner task, so it needs no lock (`NumaRegion` is `Send`, not `Sync`).
    let (tx, mut rx) = mpsc::channel::<Increment>(1024);
    runtime.spawn(async move {
        while let Some(req) = rx.recv().await {
            let slot = (req.key as usize % SLOTS_PER_NODE) * 8;
            let bytes = &mut shard.as_mut_slice()[slot..slot + 8];
            let value = u64::from_ne_bytes(bytes.try_into().unwrap()) + 1;
            bytes.copy_from_slice(&value.to_ne_bytes());
            let on_node = get_affinity().map(|a| a == cpus).unwrap_or(false);
            let _ = req.reply.send(Reply { value, on_node });
        }
    });

    Ok(NodeRuntime {
        node,
        runtime,
        requests: tx,
        pinned,
        pin_failed,
    })
}

fn main() -> Result<(), NumaError> {
    println!("=== numaperf: one Tokio runtime per NUMA node ===\n");

    let topo = Topology::discover()?;
    if topo.is_single_node() {
        println!("Single NUMA node: one runtime, so nothing is routed across nodes.");
        println!("On a multi-node machine the same code builds one runtime per node.\n");
    }

    let nodes: Vec<NodeRuntime> = topo
        .numa_nodes()
        .iter()
        .map(|n| build_node_runtime(n.id(), n.cpus().clone()))
        .collect::<Result<_, _>>()?;

    // A small front-end runtime (an accept loop in a real service) routes each request
    // to the node that owns its key. Here the owner is `key % nodes`; a real service
    // would use its own shard map.
    let front = tokio::runtime::Builder::new_current_thread()
        .build()
        .map_err(NumaError::from)?;
    let senders: Vec<_> = nodes.iter().map(|n| n.requests.clone()).collect();
    let (served, on_node, max_value) = front.block_on(async move {
        let mut replies = Vec::with_capacity(REQUESTS as usize);
        for key in 0..REQUESTS {
            let owner = (key % senders.len() as u64) as usize;
            let (reply, rx) = oneshot::channel();
            senders[owner]
                .send(Increment { key, reply })
                .await
                .expect("node runtime stopped");
            replies.push((owner, rx));
        }
        let mut served = vec![0u64; senders.len()];
        let (mut on_node, mut max_value) = (0u64, 0u64);
        for (owner, rx) in replies {
            let r = rx.await.expect("shard owner dropped a request");
            served[owner] += 1;
            on_node += r.on_node as u64;
            max_value = max_value.max(r.value);
        }
        (served, on_node, max_value)
    });

    println!(
        "{:<6} {:>8} {:>10} {:>14} {:>10}",
        "node", "workers", "pinned", "pin failures", "requests"
    );
    for (n, count) in nodes.iter().zip(&served) {
        println!(
            "{:<6} {:>8} {:>10} {:>14} {:>10}",
            n.node.as_u32(),
            n.runtime.metrics().num_workers(),
            n.pinned.load(Ordering::Relaxed),
            n.pin_failed.load(Ordering::Relaxed),
            count
        );
    }

    let total: u64 = served.iter().sum();
    let slots = nodes.len() as u64 * SLOTS_PER_NODE as u64;
    let expected_max = (REQUESTS + slots - 1) / slots;
    println!("\nServed {total} requests; highest counter {max_value} (expected {expected_max}).");
    println!("Requests served by a thread pinned to its node's CPUs: {on_node} of {total}.");
    if nodes
        .iter()
        .any(|n| n.pin_failed.load(Ordering::Relaxed) > 0)
    {
        println!("Thread affinity is not available here, so the runtimes ran unpinned.");
    }
    assert_eq!(total, REQUESTS);
    assert_eq!(max_value, expected_max);
    Ok(())
}
