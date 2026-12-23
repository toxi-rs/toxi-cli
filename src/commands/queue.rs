//! `toxi queue`: the worker, and the three read/write commands beside it.
//!
//! Every one of these talks to the queue the application talks to, built
//! from `[queue]` in `toxi.toml`. A CLI process has nothing to say about
//! an in-process queue of its own, so `driver = "memory"` is reported as
//! unconfigured rather than answered with an empty queue.

use std::io::{self, Write};
use std::sync::Arc;

use toxi_config::Config;
use toxi_queue::{PostgresBackend, Queue, QueueBackend, RedisBackend};

/// The sorted set (Redis) or table (Postgres) the queue lives in.
const QUEUE_NAME: &str = "jobs";

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

/// Build the queue the application would build.
async fn configured_queue() -> Fallible<Queue> {
    let config = Config::load()?;
    let driver = config.queue.driver.trim();

    let backend: Arc<dyn QueueBackend> = match driver {
        "redis" => {
            let url = first_set([
                config.queue.redis_url.as_str(),
                config.cache.redis_url.as_str(),
            ])
            .or_else(|| config.var("REDIS_URL"))
            .ok_or("[queue] driver is \"redis\" but no redis_url is set. \
                    Set [queue] redis_url in toxi.toml, or REDIS_URL.")?;
            Arc::new(RedisBackend::new(&url, QUEUE_NAME)?)
        }
        "postgres" | "postgresql" => {
            let url = first_set([config.database.url.as_str()])
                .or_else(|| config.var("DATABASE_URL"))
                .ok_or("[queue] driver is \"postgres\" but no database url is set. \
                        Set [database] url in toxi.toml, or DATABASE_URL.")?;
            Arc::new(PostgresBackend::connect(&url, QUEUE_NAME).await?)
        }
        "memory" | "" => {
            return Err(format!(
                "No shared queue is configured: [queue] driver is {}. \
                 A memory queue lives inside one process, so this command would \
                 have nothing to read. Set [queue] driver to \"redis\" or \
                 \"postgres\" in toxi.toml.",
                if driver.is_empty() { "unset" } else { "\"memory\"" }
            )
            .into())
        }
        other => {
            return Err(format!(
                "[queue] driver is {other:?}, which is not a backend this CLI can \
                 open. Use \"redis\" or \"postgres\"."
            )
            .into())
        }
    };

    Ok(Queue::new(backend))
}

fn first_set<'a>(candidates: impl IntoIterator<Item = &'a str>) -> Option<String> {
    candidates
        .into_iter()
        .map(str::trim)
        .find(|v| !v.is_empty())
        .map(str::to_string)
}

pub async fn queue_work(workers: usize) -> Fallible<()> {
    let queue = configured_queue().await?;
    println!("🚀 Starting queue worker with {} workers...", workers);

    let worker = toxi_queue::Worker::new(Arc::new(queue)).worker_count(workers);

    println!("✅ Queue worker started. Press Ctrl+C to stop.");
    worker.start().await;

    Ok(())
}

pub async fn queue_list() -> Fallible<()> {
    let queue = configured_queue().await?;
    println!("📊 Queue Statistics\n");

    print_counts(
        queue.count_pending().await?,
        queue.count_running().await?,
        queue.list_dead_letter().await?.len() as u64,
    );

    Ok(())
}

pub async fn queue_dlq() -> Fallible<()> {
    let queue = configured_queue().await?;
    println!("💀 Dead Letter Queue\n");

    let dlq_jobs = queue.list_dead_letter().await?;

    if dlq_jobs.is_empty() {
        println!("✨ No jobs in dead letter queue");
    } else {
        println!("Found {} jobs in DLQ:\n", dlq_jobs.len());
        for (i, job) in dlq_jobs.iter().enumerate() {
            println!("{}. Job ID: {}", i + 1, job.id);
            println!("   Name: {}", job.name);
            println!("   Attempts: {}", job.attempts);
            println!(
                "   Error: {}",
                job.error.as_ref().unwrap_or(&"Unknown".to_string())
            );
            println!();
        }
    }

    Ok(())
}

pub async fn queue_clear() -> Fallible<()> {
    let queue = configured_queue().await?;

    print!("⚠️  Are you sure you want to clear all pending jobs? (y/N): ");
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;

    if input.trim().to_lowercase() == "y" {
        println!("🗑️  Clearing queue...");
        queue.clear().await?;
        println!("✅ Queue cleared. The dead letter queue is untouched.");
    } else {
        println!("❌ Cancelled");
    }

    Ok(())
}

/// Only what the store can answer.
///
/// The counters on `QueueStats` are this process's own, and this process
/// has just started, so they would all read zero however busy the queue
/// is. These three are counted in Redis or Postgres.
fn print_counts(pending: Option<u64>, running: Option<u64>, dead_letter: u64) {
    fn cell(v: Option<u64>) -> String {
        v.map_or_else(|| "unavailable".to_string(), |n| n.to_string())
    }

    println!("┌─────────────────────────────────────┐");
    println!("│ In the queue                        │");
    println!("├─────────────────────────────────────┤");
    println!("│ Pending:             {:>14} │", cell(pending));
    println!("│ Running:             {:>14} │", cell(running));
    println!("│ Dead Letter:         {:>14} │", dead_letter);
    println!("└─────────────────────────────────────┘");
}
