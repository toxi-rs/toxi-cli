//! What each subcommand does once clap has parsed it.

use std::path::Path;
use std::process::Command;

use crate::cli::{Generator, QueueCommand};
use crate::commands;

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
            default_env: Some("development"),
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
                default_env: None,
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
