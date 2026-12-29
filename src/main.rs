use clap::Parser;

mod build_env;
mod cli;
mod commands;
mod dispatch;

use cli::{Cli, Commands, MigrateCommand, ProcessAction, SeedCommand};
use commands::output::{compile_error, error, init_colors, runtime_error};
use commands::build::{build_project, BuildOptions};
use dispatch::{dev_command, run_generator, run_queue_command, serve_command};

#[tokio::main]
async fn main() {
    init_colors();

    let cli = Cli::parse();

    let result: Result<(), Box<dyn std::error::Error>> = match cli.command {
        Commands::Serve {
            addr,
            host,
            port,
            env,
            bin,
            debug,
            skip_build,
        } => serve_command(addr, host, port, env, bin, debug, skip_build),
        Commands::New {
            name,
            project_type,
            template,
            features,
            serverless,
            orm,
        } => {
            commands::create_project_with_orm(
                &name,
                project_type,
                template,
                &features,
                serverless.as_deref(),
                orm.as_deref(),
            )
        }
        Commands::Make { generator } | Commands::Generate { generator } => {
            run_generator(generator)
        }
        Commands::Migrate { migration } => {
            match migration.unwrap_or(MigrateCommand::Run) {
                MigrateCommand::Create { name } => commands::migrate::create_migration(&name),
                MigrateCommand::Run => commands::migrate::run_migrations().await,
                MigrateCommand::Revert => commands::migrate::revert_migration().await,
                MigrateCommand::Status => commands::migrate::migration_status().await,
                MigrateCommand::Make { name, dry_run } => commands::migrate::declarative::make_migrations(name, dry_run).await,
            }
        }
        Commands::MakeMigrations { name, dry_run } => {
            commands::migrate::declarative::make_migrations(name, dry_run).await
        }
        Commands::MigrateRollback => {
            commands::migrate::revert_migration().await
        }
        Commands::Seed { seeder } => {
            match seeder.unwrap_or(SeedCommand::Run) {
                SeedCommand::Run => commands::seed::run_seeders().await,
                SeedCommand::Create { name } => commands::seed::create_seeder(&name),
            }
        }
        Commands::DbSeed => {
            commands::seed::run_seeders().await
        }
        Commands::Queue { queue } => {
            run_queue_command(queue).await
        }
        Commands::QueueWork { workers } => {
            commands::queue::queue_work(workers).await
        }
        Commands::QueueList => {
            commands::queue::queue_list().await
        }
        Commands::QueueDlq => {
            commands::queue::queue_dlq().await
        }
        Commands::QueueClear => {
            commands::queue::queue_clear().await
        }
        Commands::Doctor => {
            commands::doctor::run_doctor()
        }
        Commands::Build {
            release,
            profile,
            target,
            features,
            all_features,
            no_default_features,
            out_dir,
            frozen,
            locked,
            manifest_path,
            verbose,
        } => {
            build_project(BuildOptions {
                release,
                profile,
                target,
                features,
                all_features,
                no_default_features,
                out_dir,
                frozen,
                locked,
                manifest_path,
                verbose,
            })
        }
        Commands::Dev {
            addr,
            host,
            port,
            env,
            bin,
            watch,
            ignore,
            hot_reload: _,
            no_hot_reload,
        } => dev_command(addr, host, port, env, bin, watch, ignore, no_hot_reload),
        Commands::Version => {
            println!("toxi {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Commands::Tinker => {
            commands::tinker::run_tinker()
        }
        Commands::Profile { url, concurrency, requests } => {
            commands::profile::run(&url, concurrency, requests).await;
            Ok(())
        }
        Commands::Run { file, deps } => {
            commands::run::run_file(&file, deps.as_deref())
        }
        Commands::Deploy { target, output } => {
            commands::deploy::generate_artifacts(&target, &output)
        }
        Commands::Process { action } => {
            match action {
                ProcessAction::Start { name, release } => {
                    commands::process_manager::start_process(name, release)
                }
                ProcessAction::Stop { identifier } => {
                    commands::process_manager::stop_process(identifier)
                }
                ProcessAction::Restart { identifier } => {
                    commands::process_manager::restart_process(identifier)
                }
                ProcessAction::List => {
                    commands::process_manager::list_processes()
                }
                ProcessAction::Info { identifier } => {
                    commands::process_manager::show_process(&identifier)
                }
                ProcessAction::Monitor => {
                    commands::process_manager::monitor_processes()
                }
            }
        }
    };

    // Handle errors with proper formatting
    if let Err(err) = result {
        let err_str = err.to_string();
        
        // Categorize error by type and display with appropriate formatting
        if err_str.contains("not found")
            || err_str.contains("No such file")
            || err_str.contains("does not exist")
            || err_str.contains("build")
            || err_str.contains("compil")
            || err_str.contains("syntax")
        {
            compile_error(&err_str);
        } else if err_str.contains("connection") || err_str.contains("database") || err_str.contains("timeout") {
            runtime_error(&err_str);
        } else if err_str.contains("permission") || err_str.contains("denied") {
            error(&format!("Permission denied: {}", err_str));
        } else {
            error(&err_str);
        }
        
        std::process::exit(1);
    }
}
