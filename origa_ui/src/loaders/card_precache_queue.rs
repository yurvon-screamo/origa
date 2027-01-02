//! Background queue for the per-card pre-cache (uwuwu#3486).
//!
//! The old pre-cache handed every resource of every study card to one
//! alphabetical `buffer_unordered(20)` run: on a new device that is a storm
//! of kanji SVG and opus requests, and the requests of the card on screen
//! wait behind the tail. This queue replaces that run:
//!
//! - at most `permits` background requests are in flight (2 outside a
//!   lesson, 1 during one) — the browser's connection pool stays free for
//!   the card on screen;
//! - the audio tier runs before the SVG tier, with one permit reserved
//!   for the SVG tier while it waits (permits ≥ 2): a strict tier order
//!   starves kanji art behind the whole audio tier (thousands of files
//!   on a new device) — the reservation keeps both tiers moving;
//! - the lesson's cards go to the head of the queue.
//!
//! One queue per process, single-threaded wasm.

use std::cell::{Cell, RefCell};
use std::collections::{HashSet, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use futures::future::LocalBoxFuture;
use leptos::task::spawn_local;
use origa::domain::OrigaError;

use crate::repository::cdn_provider;

pub const PERMITS_DEFAULT: usize = 2;
pub const PERMITS_IN_LESSON: usize = 1;

/// Executes one path. Production is [`CdnRunner`]; tests inject a mock.
pub trait PrecacheRunner {
    fn run(&self, path: String) -> LocalBoxFuture<'static, Result<(), OrigaError>>;
}

/// The real runner: one cache-first CDN prefetch.
#[derive(Clone, Copy, Default)]
pub struct CdnRunner;

impl PrecacheRunner for CdnRunner {
    fn run(&self, path: String) -> LocalBoxFuture<'static, Result<(), OrigaError>> {
        Box::pin(async move { cdn_provider::prefetch_to_cache(&path).await })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    Audio,
    Svg,
}

/// Tally of one `enqueue` batch: `(total, succeeded)`. The caller settles
/// the cache state when the batch finished.
#[derive(Default)]
pub struct RunStats {
    total: Cell<usize>,
    done: Cell<usize>,
    succeeded: Cell<usize>,
    waker: RefCell<Option<Waker>>,
}

impl RunStats {
    pub fn result(&self) -> (usize, usize) {
        (self.total.get(), self.succeeded.get())
    }

    /// Resolves when every path of the batch finished (either way).
    pub fn finished(self: &Rc<Self>) -> impl Future<Output = ()> {
        RunFinished {
            stats: self.clone(),
        }
    }
}

/// Future over a shared [`RunStats`]: ready once `done == total`.
struct RunFinished {
    stats: Rc<RunStats>,
}

impl Future for RunFinished {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let stats = &self.stats;
        if stats.done.get() >= stats.total.get() {
            return Poll::Ready(());
        }
        *stats.waker.borrow_mut() = Some(cx.waker().clone());
        Poll::Pending
    }
}

type DoneCallback = Rc<dyn Fn(&str)>;

struct Entry {
    path: String,
    stats: Rc<RunStats>,
    on_done: Option<DoneCallback>,
    tier: Tier,
}

#[derive(Default)]
struct Inner {
    /// Lesson cards, in lesson order — always served first.
    head: VecDeque<Entry>,
    audio: VecDeque<Entry>,
    svg: VecDeque<Entry>,
    /// Every path handed to the queue in this process: queued, running or
    /// finished. A repeat is skipped (the old run's `dedup`).
    known: HashSet<String>,
    in_flight: usize,
    audio_in_flight: usize,
    svg_in_flight: usize,
    permits: usize,
}

fn take_queued(inner: &mut Inner, path: &str) -> Option<Entry> {
    let position = inner
        .head
        .iter()
        .chain(&inner.audio)
        .chain(&inner.svg)
        .position(|e| e.path == path)?;
    let (head_len, audio_len) = (inner.head.len(), inner.audio.len());
    let (queue, index) = if position < head_len {
        (&mut inner.head, position)
    } else if position - head_len < audio_len {
        (&mut inner.audio, position - head_len)
    } else {
        (&mut inner.svg, position - head_len - audio_len)
    };
    queue.remove(index)
}

fn pump<R: PrecacheRunner + 'static>(runner: &Rc<R>, inner: &Rc<RefCell<Inner>>) {
    loop {
        let entry = {
            let mut state = inner.borrow_mut();
            if state.in_flight >= state.permits {
                return;
            }
            // Anti-starvation: with ≥2 permits and the audio tier holding
            // every slot but one, the free slot goes to the waiting SVG
            // tier instead of the next audio file.
            let svg_reserved = state.permits >= 2
                && !state.svg.is_empty()
                && state.svg_in_flight == 0
                && state.audio_in_flight >= state.permits - 1;
            let next = state.head.pop_front().or_else(|| {
                if svg_reserved {
                    state.svg.pop_front()
                } else {
                    state.audio.pop_front().or_else(|| state.svg.pop_front())
                }
            });
            let Some(entry) = next else {
                return;
            };
            state.in_flight += 1;
            match entry.tier {
                Tier::Audio => state.audio_in_flight += 1,
                Tier::Svg => state.svg_in_flight += 1,
            }
            entry
        };
        let runner = runner.clone();
        let inner = inner.clone();
        spawn_local(async move {
            let result = runner.run(entry.path.clone()).await;
            finish(&runner, &inner, entry, result);
        });
    }
}

fn finish<R: PrecacheRunner + 'static>(
    runner: &Rc<R>,
    inner: &Rc<RefCell<Inner>>,
    entry: Entry,
    result: Result<(), OrigaError>,
) {
    if let Err(e) = &result {
        tracing::warn!(path = %entry.path, error = ?e, "Failed to prefetch");
    }
    {
        let mut state = inner.borrow_mut();
        state.in_flight -= 1;
        match entry.tier {
            Tier::Audio => state.audio_in_flight -= 1,
            Tier::Svg => state.svg_in_flight -= 1,
        }
    }
    let stats = entry.stats;
    if result.is_ok() {
        stats.succeeded.set(stats.succeeded.get() + 1);
    }
    stats.done.set(stats.done.get() + 1);
    if let Some(on_done) = &entry.on_done {
        on_done(&entry.path);
    }
    if stats.done.get() >= stats.total.get() {
        if let Some(waker) = stats.waker.borrow_mut().take() {
            waker.wake();
        }
    }
    pump(runner, inner);
}

/// Background pre-cache queue with tiers, a permit limit and a priority head.
#[derive(Clone)]
pub struct CardPrecacheQueue<R: PrecacheRunner> {
    runner: Rc<R>,
    inner: Rc<RefCell<Inner>>,
}

thread_local! {
    static GLOBAL: RefCell<Option<CardPrecacheQueue<CdnRunner>>> = const { RefCell::new(None) };
}

/// The process queue (lazy, single-threaded).
pub fn global() -> CardPrecacheQueue<CdnRunner> {
    GLOBAL.with(|cell| {
        let mut slot = cell.borrow_mut();
        slot.get_or_insert_with(|| CardPrecacheQueue::new(CdnRunner))
            .clone()
    })
}

impl<R: PrecacheRunner + 'static> CardPrecacheQueue<R> {
    pub fn new(runner: R) -> Self {
        Self {
            runner: Rc::new(runner),
            inner: Rc::new(RefCell::new(Inner {
                permits: PERMITS_DEFAULT,
                ..Inner::default()
            })),
        }
    }

    /// Adds the paths to the tail of their tier and returns the batch tally.
    /// A path already known to the queue is skipped and not counted.
    /// `on_done` fires per finished path (progress UI).
    pub fn enqueue_with_progress(
        &self,
        paths: Vec<String>,
        tier: Tier,
        on_done: Option<DoneCallback>,
    ) -> Rc<RunStats> {
        let stats = Rc::new(RunStats::default());
        {
            let mut state = self.inner.borrow_mut();
            let mut fresh: Vec<String> = Vec::new();
            for path in paths {
                if state.known.insert(path.clone()) {
                    fresh.push(path);
                }
            }
            let queue = match tier {
                Tier::Audio => &mut state.audio,
                Tier::Svg => &mut state.svg,
            };
            let added = fresh.len();
            stats.total.set(added);
            queue.extend(fresh.into_iter().map(|path| Entry {
                path,
                stats: stats.clone(),
                on_done: on_done.clone(),
                tier,
            }));
        }
        self.pump();
        stats
    }

    /// Moves the resources of these cards to the head of the queue. A path
    /// still waiting is moved, not duplicated; an unknown path is added —
    /// so a lesson that mounted before the pre-cache started still gets its
    /// resources first. A running path is left alone.
    pub fn prioritize(&self, paths: Vec<String>) {
        let moved: Vec<Entry> = {
            let mut state = self.inner.borrow_mut();
            paths
                .into_iter()
                .filter_map(|path| {
                    if state.known.insert(path.clone()) {
                        // The plan's tier rule, for a path the queue has
                        // never seen: kanji SVG goes to the SVG tier.
                        let tier = if path.starts_with("kanji_") {
                            Tier::Svg
                        } else {
                            Tier::Audio
                        };
                        Some(Entry {
                            path,
                            stats: Rc::new(RunStats::default()),
                            on_done: None,
                            tier,
                        })
                    } else {
                        // A waiting batch entry keeps its tally and callback.
                        take_queued(&mut state, &path)
                    }
                })
                .collect()
        };
        self.inner.borrow_mut().head.extend(moved);
        self.pump();
    }

    /// Changes the in-flight limit and starts what the new limit allows.
    pub fn set_background_permits(&self, permits: usize) {
        self.inner.borrow_mut().permits = permits.max(1);
        self.pump();
    }

    fn pump(&self) {
        pump(&self.runner, &self.inner);
    }
}

pub fn enqueue_global_with_progress(
    paths: Vec<String>,
    tier: Tier,
    on_done: impl Fn(&str) + 'static,
) -> Rc<RunStats> {
    global().enqueue_with_progress(paths, tier, Some(Rc::new(on_done)))
}

pub fn prioritize_global(paths: Vec<String>) {
    global().prioritize(paths)
}

pub fn set_global_permits(permits: usize) {
    global().set_background_permits(permits);
}

#[cfg(test)]
mod tests;
