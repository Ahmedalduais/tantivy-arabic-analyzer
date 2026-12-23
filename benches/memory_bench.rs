//! Deterministic heap-allocation probe for the Arabic analyzer pipeline.
//!
//! Run alone with:
//!
//! ```text
//! cargo bench --bench memory_bench
//! ```
//!
//! This target does not time anything: it installs a counting global allocator
//! and prints how many heap allocation requests, how many requested bytes, and
//! how many peak live heap bytes one benchmark workload needs. Setup and
//! warm-up allocations are excluded so the numbers describe the measured work
//! itself:
//!
//! - `analysis/unvocalized_10k` and `analysis/vocalized_10k`: one complete
//!   10,000-word analysis batch through `ArabicAnalyzerConfig::default()`
//!   (`arabic_search`) over the same workloads as `analyze_bench`. Retained
//!   analyzer buffers are allocated during a warm-up batch first, so the
//!   reported figures are the transient per-batch cost.
//! - `indexing_ram/4000_docs`: building a 4,000-document in-memory Tantivy
//!   0.27 index (same schema, analyzer, writer budget, and commit path as
//!   `index_bench`) over the 40 corpus documents repeated 100 times. Setup
//!   (schema, empty index, analyzer registration) is outside the counters;
//!   `retained_bytes` covers the heap kept by the in-memory index after the
//!   writer and merge threads are done. For indexing an auxiliary
//!   `peak_rss_bytes` / `peak_rss_delta_bytes` pair reports the whole-process
//!   peak RSS from the OS (Windows `GetProcessMemoryInfo`, Linux `/proc`),
//!   measured relative to the peak already reached before the build.
//!
//! Counter semantics: every `alloc`, `alloc_zeroed`, and `realloc` call made
//! while counting is one allocation request; `bytes_requested` sums their
//! requested sizes (`realloc` counts its new size); `peak_live_bytes` is the
//! highest live heap usage above the pre-measurement baseline; and
//! `retained_bytes` is live heap at the end minus that baseline (zero for the
//! analysis batches, positive for the retained index). Counting is global, so
//! for the multi-threaded index build it includes worker and merge threads.

#[path = "common/mod.rs"]
mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};

use tantivy::Index;
use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};

struct CountingAllocator;

static COUNTING: AtomicBool = AtomicBool::new(false);
static ALLOC_CALLS: AtomicUsize = AtomicUsize::new(0);
static BYTES_REQUESTED: AtomicUsize = AtomicUsize::new(0);
static LIVE_BYTES: AtomicIsize = AtomicIsize::new(0);
static PEAK_LIVE_BYTES: AtomicIsize = AtomicIsize::new(0);

/// Updates live and peak heap accounting after `size` bytes are obtained.
fn note_alloc(size: usize) {
    let live = LIVE_BYTES.fetch_add(size as isize, Ordering::Relaxed) + size as isize;
    let mut peak = PEAK_LIVE_BYTES.load(Ordering::Relaxed);
    while live > peak {
        match PEAK_LIVE_BYTES.compare_exchange_weak(
            peak,
            live,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => break,
            Err(observed) => peak = observed,
        }
    }
    if COUNTING.load(Ordering::Relaxed) {
        ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        BYTES_REQUESTED.fetch_add(size, Ordering::Relaxed);
    }
}

/// Updates live heap accounting when `size` bytes are released.
fn note_dealloc(size: usize) {
    LIVE_BYTES.fetch_sub(size as isize, Ordering::Relaxed);
}

/// Updates live accounting after `realloc` changes a block from `old` to `new`.
fn note_realloc(old_size: usize, new_size: usize) {
    let delta = new_size as isize - old_size as isize;
    let live = LIVE_BYTES.fetch_add(delta, Ordering::Relaxed) + delta;
    let mut peak = PEAK_LIVE_BYTES.load(Ordering::Relaxed);
    while live > peak {
        match PEAK_LIVE_BYTES.compare_exchange_weak(
            peak,
            live,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => break,
            Err(observed) => peak = observed,
        }
    }
    if COUNTING.load(Ordering::Relaxed) {
        ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        BYTES_REQUESTED.fetch_add(new_size, Ordering::Relaxed);
    }
}

// SAFETY: every method forwards to the system allocator with the caller's
// pointer and layout unchanged; the atomics only observe sizes and never touch
// the returned memory.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            note_alloc(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            note_alloc(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        note_dealloc(layout.size());
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            note_realloc(layout.size(), new_size);
        }
        new_ptr
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[derive(Debug)]
struct MemoryReport {
    alloc_calls: usize,
    bytes_requested: usize,
    peak_live_bytes: usize,
    retained_bytes: isize,
}

/// Runs `f` while counting heap requests and returns its report.
fn measure<T>(f: impl FnOnce() -> T) -> (T, MemoryReport) {
    let baseline = LIVE_BYTES.load(Ordering::Relaxed);
    PEAK_LIVE_BYTES.store(baseline, Ordering::Relaxed);
    ALLOC_CALLS.store(0, Ordering::Relaxed);
    BYTES_REQUESTED.store(0, Ordering::Relaxed);
    COUNTING.store(true, Ordering::SeqCst);
    let value = f();
    COUNTING.store(false, Ordering::SeqCst);
    let alloc_calls = ALLOC_CALLS.load(Ordering::Relaxed);
    let bytes_requested = BYTES_REQUESTED.load(Ordering::Relaxed);
    let peak_live_bytes = (PEAK_LIVE_BYTES.load(Ordering::Relaxed) - baseline).max(0) as usize;
    let retained_bytes = LIVE_BYTES.load(Ordering::Relaxed) - baseline;
    (
        value,
        MemoryReport {
            alloc_calls,
            bytes_requested,
            peak_live_bytes,
            retained_bytes,
        },
    )
}

#[cfg(windows)]
fn process_peak_rss_bytes() -> Option<usize> {
    use std::ffi::c_void;

    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut c_void,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    let mut counters = ProcessMemoryCounters {
        cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
        page_fault_count: 0,
        peak_working_set_size: 0,
        working_set_size: 0,
        quota_peak_paged_pool_usage: 0,
        quota_paged_pool_usage: 0,
        quota_peak_non_paged_pool_usage: 0,
        quota_non_paged_pool_usage: 0,
        pagefile_usage: 0,
        peak_pagefile_usage: 0,
    };
    // SAFETY: `GetCurrentProcess` returns a pseudo-handle that needs no
    // closing; `counters` is a valid writable buffer whose `cb` is its size.
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counters,
            std::mem::size_of::<ProcessMemoryCounters>() as u32,
        )
    };
    (ok != 0).then_some(counters.peak_working_set_size)
}

#[cfg(target_os = "linux")]
fn process_peak_rss_bytes() -> Option<usize> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kb: usize = rest.trim().split_whitespace().next()?.parse().ok()?;
            return Some(kb * 1024);
        }
    }
    None
}

#[cfg(not(any(windows, target_os = "linux")))]
fn process_peak_rss_bytes() -> Option<usize> {
    None
}

fn measure_analysis(label: &str, analyzer: &mut ArabicAnalyzer, docs: &[String]) {
    // Warm up first: retained scratch buffers (token text, normalization,
    // stop-word, and stemmer buffers) and lazily grown capacities are part of
    // the steady-state analyzer, not of the per-batch cost reported below.
    let expected_tokens = common::analyze_all(analyzer, docs);
    assert!(expected_tokens > 0, "analysis must produce tokens");
    let (tokens, report) = measure(|| common::analyze_all(analyzer, docs));
    assert_eq!(tokens, expected_tokens, "analysis output must be stable");
    let words = common::count_words(docs);
    assert_eq!(words, common::TARGET_WORDS, "workload must be 10,000 words");
    println!(
        "memory_bench {label} alloc_calls={} bytes_requested={} peak_live_bytes={} retained_bytes={} tokens={tokens} docs={} words={words}",
        report.alloc_calls,
        report.bytes_requested,
        report.peak_live_bytes,
        report.retained_bytes,
        docs.len()
    );
}

fn measure_indexing() {
    let base = common::index::corpus_docs();
    let docs = common::index::repeated_docs(&base, 100);
    assert_eq!(docs.len(), 4_000, "indexing workload must be 4,000 docs");

    // Warm up Tantivy's global thread pools and lazy allocator caches on a
    // small build, then drop it so it is not part of the baseline.
    {
        let (schema, fields) = common::index::build_schema();
        let warm_index = Index::create_in_ram(schema);
        common::index::register_analyzer(&warm_index);
        common::index::add_and_commit(&warm_index, fields, &base)
            .expect("warm-up index build must succeed");
    }

    let peak_rss_before = process_peak_rss_bytes();
    let (schema, fields) = common::index::build_schema();
    let index = Index::create_in_ram(schema);
    common::index::register_analyzer(&index);
    let ((), report) = measure(|| {
        common::index::add_and_commit(&index, fields, &docs)
            .expect("benchmark index build must succeed");
    });
    let peak_rss_after = process_peak_rss_bytes();
    let peak_rss_delta = match (peak_rss_before, peak_rss_after) {
        (Some(before), Some(after)) => Some(after.saturating_sub(before)),
        _ => None,
    };
    let segment_count = index
        .searchable_segment_ids()
        .expect("in-memory index must expose its segments")
        .len();
    assert!(segment_count > 0, "committed index must have segments");
    println!(
        "memory_bench indexing_ram/4000_docs alloc_calls={} bytes_requested={} peak_live_bytes={} retained_bytes={} peak_rss_bytes={} peak_rss_delta_bytes={} docs={} segments={segment_count}",
        report.alloc_calls,
        report.bytes_requested,
        report.peak_live_bytes,
        report.retained_bytes,
        peak_rss_after.map_or_else(|| "n/a".to_owned(), |value| value.to_string()),
        peak_rss_delta.map_or_else(|| "n/a".to_owned(), |value| value.to_string()),
        docs.len()
    );
    drop(index);
}

fn main() {
    let unvocalized = common::build_workload(&common::unvocalized_sources(), common::TARGET_WORDS);
    let vocalized = common::build_workload(&common::vocalized_sources(), common::TARGET_WORDS);
    let mut analyzer = ArabicAnalyzer::new(ArabicAnalyzerConfig::default());
    measure_analysis("analysis/unvocalized_10k", &mut analyzer, &unvocalized);
    measure_analysis("analysis/vocalized_10k", &mut analyzer, &vocalized);
    measure_indexing();
}
