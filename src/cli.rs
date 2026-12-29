//! The clap command tree: every subcommand, flag and argument `toxi` accepts.

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "toxi")]
#[command(version)]
#[command(about = "Toxi Framework CLI", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Start the current project in release mode
    Serve {
        /// Address to bind to
        #[arg(short, long)]
        addr: Option<String>,
        /// Host override passed to the project as SERVER_HOST
        #[arg(long)]
        host: Option<String>,
        /// Port override passed to the project as SERVER_PORT
        #[arg(long)]
        port: Option<u16>,
        /// Environment passed to the project as TOXI_ENV. Unset means production
        #[arg(long)]
        env: Option<String>,
        /// Run a specific binary target instead of the default
        #[arg(long)]
        bin: Option<String>,
        /// Run in debug mode (default is release)
        #[arg(long)]
        debug: bool,
        /// Skip cargo build; run existing binary (use with caution)
        #[arg(long)]
        skip_build: bool,
    },
    /// Create a new Toxi project
    New {
        /// Project name
        name: String,
        /// Project type: api, fullstack, microservice, serverless, bare
        #[arg(short = 't', long = "project-type", visible_alias = "type")]
        project_type: Option<String>,
        /// The same thing under another name. Aliases: web = fullstack,
        /// minimal = api, byo = bare
        #[arg(long)]
        template: Option<String>,
        /// Comma-separated feature list accepted for compatibility with published docs
        #[arg(long, value_delimiter = ',')]
        features: Vec<String>,
        /// Make the project ready to run as a function on this platform:
        /// vercel. Works with --type api, fullstack or bare
        #[arg(long, value_name = "PLATFORM")]
        serverless: Option<String>,
        /// Data layer to wire in: diesel, seaorm, sqlx, toxi-db or none.
        /// diesel, seaorm, sqlx and none use the bare layout
        #[arg(long, value_name = "ORM")]
        orm: Option<String>,
    },
    /// Generate code
    Generate {
        #[command(subcommand)]
        generator: Generator,
    },
    /// Generate code using the legacy alias
    #[command(hide = true)]
    Make {
        #[command(subcommand)]
        generator: Generator,
    },
    /// Database migrations
    Migrate {
        #[command(subcommand)]
        migration: Option<MigrateCommand>,
    },
    /// Generate a declarative migration by diffing models with current schema
    #[command(name = "make-migrations")]
    MakeMigrations {
        /// Name of the migration
        name: Option<String>,
        /// Dry run: show SQL without writing files
        #[arg(long)]
        dry_run: bool,
    },
    /// Roll back the last migration using the documented alias
    #[command(name = "migrate:rollback", hide = true)]
    MigrateRollback,
    /// Database seeders
    Seed {
        #[command(subcommand)]
        seeder: Option<SeedCommand>,
    },
    /// Run seeders using the documented alias
    #[command(name = "db:seed", hide = true)]
    DbSeed,
    /// Queue management
    Queue {
        #[command(subcommand)]
        queue: QueueCommand,
    },
    /// Start queue worker using the documented alias
    #[command(name = "queue:work", hide = true)]
    QueueWork {
        #[arg(short, long, default_value_t = 4)]
        workers: usize,
    },
    /// List queue statistics using the documented alias
    #[command(name = "queue:list", hide = true)]
    QueueList,
    /// List dead letter queue using the documented alias
    #[command(name = "queue:dlq", hide = true)]
    QueueDlq,
    /// Clear pending jobs using the documented alias
    #[command(name = "queue:clear", hide = true)]
    QueueClear,
    /// System health check
    Doctor,
    /// Production build
    Build {
        /// Build with the release profile
        #[arg(short, long)]
        release: bool,
        /// Build with a named profile, such as dist. Overrides --release
        #[arg(long)]
        profile: Option<String>,
        /// Target triple to cross compile for
        #[arg(long)]
        target: Option<String>,
        /// Comma separated features to enable
        #[arg(long)]
        features: Option<String>,
        /// Build all features
        #[arg(long)]
        all_features: bool,
        /// Disable default features
        #[arg(long)]
        no_default_features: bool,
        /// Copy final artifacts to this directory
        #[arg(long)]
        out_dir: Option<String>,
        /// Require Cargo.lock is up to date
        #[arg(long)]
        frozen: bool,
        /// Require Cargo.lock is present
        #[arg(long)]
        locked: bool,
        /// Path to Cargo.toml
        #[arg(long)]
        manifest_path: Option<String>,
        /// Pass -v to cargo
        #[arg(short = 'v', long)]
        verbose: bool,
    },
    /// Start development server with hot reload
    Dev {
        /// Address to bind to (host:port)
        #[arg(short, long)]
        addr: Option<String>,
        /// Host passed to the project as SERVER_HOST
        #[arg(long)]
        host: Option<String>,
        /// Port passed to the project as SERVER_PORT
        #[arg(long)]
        port: Option<u16>,
        /// Environment passed to the project as TOXI_ENV. Defaults to development
        #[arg(long)]
        env: Option<String>,
        /// Run a specific binary target instead of the default
        #[arg(long)]
        bin: Option<String>,
        /// Paths to watch, replacing the default set. Repeatable
        #[arg(long = "watch")]
        watch: Vec<String>,
        /// Extra substrings to ignore, on top of target, node_modules and .git
        #[arg(long = "ignore")]
        ignore: Vec<String>,
        /// Hot reload, which is already the default
        #[arg(long = "hot-reload")]
        hot_reload: bool,
        /// Build and run once, with no watcher
        #[arg(long = "no-hot-reload", conflicts_with = "hot_reload")]
        no_hot_reload: bool,
    },
    /// Print the installed CLI version
    Version,
    /// Open an interactive console (REPL) for your project
    Tinker,
    /// Benchmark/profile an HTTP target URL
    Profile {
        /// Target URL to load test
        url: String,
        /// Concurrency level (number of parallel workers)
        #[arg(short, long, default_value_t = 10)]
        concurrency: usize,
        /// Total number of requests to perform
        #[arg(short, long, default_value_t = 100)]
        requests: usize,
    },
    /// Run a single Rust file as a script (standalone or within a project)
    Run {
        /// Path to the Rust file to execute
        file: String,
        /// Extra dependencies to include (crate names, comma-separated)
        #[arg(long)]
        deps: Option<String>,
    },
    /// Generate deployment artifacts for serverless/container targets
    Deploy {
        /// Target platform: aws-lambda, docker or vercel
        #[arg(short, long, default_value = "aws-lambda")]
        target: String,
        /// Output directory for artifacts
        #[arg(short, long, default_value = "deploy")]
        output: String,
    },
    /// Process management (PM2-style)
    #[command(name = "pm2")]
    Process {
        #[command(subcommand)]
        action: ProcessAction,
    },
}

#[derive(Subcommand)]
pub enum ProcessAction {
    /// Start a process in the background
    Start {
        /// Process name
        name: Option<String>,
        /// Run in release mode
        #[arg(long)]
        release: bool,
    },
    /// Stop a running process
    Stop {
        /// Process name or ID
        identifier: Option<String>,
    },
    /// Restart a process
    Restart {
        /// Process name or ID
        identifier: Option<String>,
    },
    /// List all running processes
    List,
    /// Show detailed info about a process
    Info {
        /// Process name or ID
        identifier: String,
    },
    /// Monitor processes in real-time
    Monitor,
}

#[derive(Subcommand)]
pub enum Generator {
    /// Generate a model
    Model {
        name: String,
        #[arg(value_name = "FIELD")]
        fields: Vec<String>,
    },
    /// Generate a route module
    Route { name: String },
    /// Generate a controller
    Controller { name: String },
    /// Generate middleware
    Middleware { name: String },
    /// Generate a service
    Service { name: String },
    /// Generate a validator
    Validator { name: String },
    /// Generate a background job
    Job { name: String },
    /// Generate an authorization policy
    Policy { name: String },
    /// Generate a domain event
    Event { name: String },
    /// Generate a migration file
    Migration { name: String },
    /// Generate a seeder file
    Seeder { name: String },
}

#[derive(Subcommand)]
pub enum MigrateCommand {
    /// Create a new migration, with the project's tool when it has one
    #[command(visible_aliases = ["new", "generate"])]
    Create { name: String },
    /// Run pending migrations
    #[command(visible_alias = "up")]
    Run,
    /// Revert the last migration
    #[command(visible_aliases = ["rollback", "down"])]
    Revert,
    /// Show migration status
    Status,
    /// Generate a declarative migration
    #[command(name = "make")]
    Make {
        /// Name of the migration
        name: Option<String>,
        /// Dry run
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
pub enum SeedCommand {
    /// Run database seeders
    Run,
    /// Create a new seeder
    Create { name: String },
}

#[derive(Subcommand)]
pub enum QueueCommand {
    /// Start queue worker
    Work {
        #[arg(short, long, default_value_t = 4)]
        workers: usize,
    },
    /// List queue statistics
    List,
    /// List dead letter queue
    Dlq,
    /// Clear all pending jobs
    Clear,
}
