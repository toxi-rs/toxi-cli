//! What each subcommand does once clap has parsed it.

use std::path::Path;
use std::process::Command;

use crate::cli::{Generator, QueueCommand};
use crate::commands;
use crate::commands::output::{build_failed, build_success, header, info};

pub fn run_generator(generator: Generator) -> std::result::Result<(), Box<dyn std::error::Error>> {
    match generator {
        Generator::Model { name, fields } => commands::make::make_model(&name, &fields)?,
        Generator::Route { name } => commands::make::make_route(&name)?,
        Generator::Controller { name } => commands::make::make_controller(&name)?,
        Generator::Middleware { name } => commands::make::make_middleware(&name)?,
        Generator::Service { name } => commands::make::make_service(&name)?,
        Generator::Validator { name } => commands::make::make_validator(&name)?,
        Generator::Job { name } => commands::make::make_job(&name)?,
        Generator::Policy { name } => commands::make::make_policy(&name)?,
        Generator::Event { name } => commands::make::make_event(&name)?,
        Generator::Migration { name } => commands::migrate::create_migration(&name)?,
        Generator::Seeder { name } => commands::seed::create_seeder(&name)?,
    }
    Ok(())
}

pub fn serve_command(
    addr: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    env: Option<String>,
    bin: Option<String>,
    debug: bool,
    skip_build: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut run_opts = resolve_run_options(addr, host, port, env)?;
    run_opts.bin = bin;
    let release = !debug;
    if skip_build {
        let bin_name = run_opts.bin.as_deref().unwrap_or("app");
        let binary_path = if release { "target/release/" } else { "target/debug/" };
        let full_path = format!("{}{}", binary_path, bin_name);
        if !Path::new(&full_path).exists() {
            commands::output::error("Binary not found, build first or remove --skip-build");
            std::process::exit(1);
        }
        let mut cmd = Command::new(&full_path);
        commands::dev::apply_run_env(&mut cmd, &run_opts);
        let status = cmd.status()?;
        if !status.success() {
            std::process::exit(status.code().unwrap_or(1));
        }
        Ok(())
    } else {
        commands::dev::run_project_once(release, &run_opts)
            .map_err(|e| e as Box<dyn std::error::Error>)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn dev_command(
    addr: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    env: Option<String>,
    bin: Option<String>,
    watch: Vec<String>,
    ignore: Vec<String>,
    no_hot_reload: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let run_opts = resolve_run_options(addr, host, port, env.clone())?;
    let options = commands::dev::DevOptions {
        run: commands::dev::RunOptions {
            host: run_opts.host,
            port: run_opts.port,
            env,
            bin,
        },
        watch: watch.into_iter().map(Into::into).collect(),
        ignore,
        hot_reload: !no_hot_reload,
    };
    commands::dev::start_dev_server(options)
}

pub async fn run_queue_command(
    queue: QueueCommand,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    match queue {
        QueueCommand::Work { workers } => commands::queue::queue_work(workers).await?,
        QueueCommand::List => commands::queue::queue_list().await?,
        QueueCommand::Dlq => commands::queue::queue_dlq().await?,
        QueueCommand::Clear => commands::queue::queue_clear().await?,
    }
    Ok(())
}

pub struct BuildOptions {
    pub release: bool,
    pub profile: Option<String>,
    pub target: Option<String>,
    pub features: Option<String>,
    pub all_features: bool,
    pub no_default_features: bool,
    pub out_dir: Option<String>,
    pub frozen: bool,
    pub locked: bool,
    pub manifest_path: Option<String>,
    pub verbose: bool,
}

pub fn build_project(opts: BuildOptions) -> Result<(), Box<dyn std::error::Error>> {
    header("Building Toxi project");

    let mut command = Command::new("cargo");
    command.arg("build");

    if let Some(profile) = opts.profile {
        command.arg("--profile").arg(profile);
    } else if opts.release {
        command.arg("--release");
        info("Building in release mode");
    }

    if let Some(target) = opts.target {
        command.arg("--target").arg(target);
    }

    if let Some(features) = opts.features {
        command.arg("--features").arg(features);
    }
    if opts.all_features {
        command.arg("--all-features");
    }
    if opts.no_default_features {
        command.arg("--no-default-features");
    }

    if let Some(out_dir) = opts.out_dir {
        command.arg("--out-dir").arg(out_dir);
    }

    if opts.frozen {
        command.arg("--frozen");
    }
    if opts.locked {
        command.arg("--locked");
    }

    if let Some(manifest_path) = opts.manifest_path {
        command.arg("--manifest-path").arg(manifest_path);
    }

    if opts.verbose {
        command.arg("-v");
    }

    let status = command
        .status()
        .map_err(|err| Box::new(std::io::Error::other(err.to_string())) as Box<dyn std::error::Error>)?;

    if status.success() {
        build_success("Compilation completed successfully");
        Ok(())
    } else {
        build_failed("Cargo build process returned errors");
        Err("Build failed".into())
    }
}

fn resolve_run_options(
    addr: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    env: Option<String>,
) -> Result<commands::dev::RunOptions, Box<dyn std::error::Error>> {
    match parse_addr_opt(&addr) {
        Ok((addr_host, addr_port)) => {
            Ok(commands::dev::RunOptions {
                host: host.or(addr_host),
                port: port.or(addr_port),
                env,
                bin: None,
            })
        }
        Err(e) => Err(e),
    }
}

fn parse_addr_opt(addr: &Option<String>) -> Result<(Option<String>, Option<u16>), Box<dyn std::error::Error>> {
    if addr.is_none() {
        return Ok((None, None));
    }
    
    let addr = addr.as_ref().unwrap();
    let Some((host, port)) = addr.rsplit_once(':') else {
        return Err(format!("invalid address `{addr}`; expected host:port").into());
    };

    let port = port
        .parse::<u16>()
        .map_err(|_| format!("invalid port in address `{addr}`"))?;

    Ok((Some(host.to_string()), Some(port)))
}

#[cfg(test)]
mod tests {
    use super::parse_addr_opt;

    #[test]
    fn parses_host_and_port_from_addr() {
        let (host, port) = parse_addr_opt(&Some("127.0.0.1:8080".to_string())).unwrap();
        assert_eq!(host.as_deref(), Some("127.0.0.1"));
        assert_eq!(port, Some(8080));
    }

    #[test]
    fn rejects_invalid_addr() {
        assert!(parse_addr_opt(&Some("not-an-addr".to_string())).is_err());
    }
}
