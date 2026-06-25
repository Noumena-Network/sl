/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

pub mod error;

use std::fs::File;
use std::io::Read;
#[cfg(target_os = "macos")]
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use anyhow::bail;
use anyhow::format_err;
use clap::Arg;
use clap::Command;
use commitcloudsubscriber::CommitCloudConfig;
use commitcloudsubscriber::CommitCloudTcpReceiverService;
use commitcloudsubscriber::CommitCloudWorkspaceSubscriberService;
use log::info;

/// This is what we're going to decode toml config into.
/// Each field is optional, meaning that it doesn't have to be present in TOML.
#[derive(Debug, Default)]
pub struct Config {
    pub title: Option<String>,
    /// [commitcloud] section: commitcloudlib provides description of it
    pub commitcloud: Option<CommitCloudConfig>,
}

const MAX_CONFIG_BYTES: usize = 64 * 1024;

fn read_config(path: impl AsRef<Path>) -> Result<Config> {
    let path = path.as_ref();
    let mut file =
        File::open(path).with_context(|| format!("opening config {}", path.display()))?;
    let mut buf = Vec::new();
    let mut handle = (&mut file).take((MAX_CONFIG_BYTES as u64) + 1);
    handle.read_to_end(&mut buf)?;
    if buf.len() > MAX_CONFIG_BYTES {
        bail!(
            "config at {} exceeds {} bytes",
            path.display(),
            MAX_CONFIG_BYTES
        );
    }
    let content = String::from_utf8(buf)
        .with_context(|| format!("invalid UTF-8 in config {}", path.display()))?;
    let value =
        toml::from_str(&content).with_context(|| format!("parsing config {}", path.display()))?;
    Config::from_toml_value(path, value)
}

impl Config {
    fn from_toml_value(path: &Path, value: toml::Value) -> Result<Self> {
        let Some(table) = value.as_table() else {
            bail!("config {} must be a TOML table", path.display());
        };

        let title = optional_string_field(table, "title", path)?;
        let commitcloud = match table.get("commitcloud") {
            None => None,
            Some(value) => Some(parse_commitcloud_config(path, value)?),
        };

        Ok(Self { title, commitcloud })
    }
}

fn parse_commitcloud_config(path: &Path, value: &toml::Value) -> Result<CommitCloudConfig> {
    let Some(table) = value.as_table() else {
        bail!(
            "config {} key 'commitcloud' must be a table",
            path.display()
        );
    };

    let mut config = CommitCloudConfig::default();
    if let Some(value) = table.get("polling_update_url") {
        config.polling_update_url = Some(required_string_field(
            value,
            "commitcloud.polling_update_url",
            path,
        )?);
    }
    if let Some(value) = table.get("connected_subscribers_path") {
        config.connected_subscribers_path = Some(PathBuf::from(required_string_field(
            value,
            "commitcloud.connected_subscribers_path",
            path,
        )?));
    }
    if let Some(value) = table.get("user_token_path") {
        config.user_token_path = Some(PathBuf::from(required_string_field(
            value,
            "commitcloud.user_token_path",
            path,
        )?));
    }
    if let Some(value) = table.get("cloudsync_retries") {
        config.cloudsync_retries =
            required_u32_field(value, "commitcloud.cloudsync_retries", path)?;
    }
    if let Some(value) = table.get("tcp_receiver_port") {
        config.tcp_receiver_port =
            required_u16_field(value, "commitcloud.tcp_receiver_port", path)?;
    }

    Ok(config)
}

fn optional_string_field(table: &toml::Table, key: &str, path: &Path) -> Result<Option<String>> {
    match table.get(key) {
        None => Ok(None),
        Some(value) => Ok(Some(required_string_field(value, key, path)?)),
    }
}

fn required_string_field(value: &toml::Value, key: &str, path: &Path) -> Result<String> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format_err!("config {} key '{}' must be a string", path.display(), key))
}

fn required_u32_field(value: &toml::Value, key: &str, path: &Path) -> Result<u32> {
    let value = value
        .as_integer()
        .ok_or_else(|| format_err!("config {} key '{}' must be an integer", path.display(), key))?;
    u32::try_from(value).map_err(|_| {
        format_err!(
            "config {} key '{}' must be a non-negative 32-bit integer",
            path.display(),
            key
        )
    })
}

fn required_u16_field(value: &toml::Value, key: &str, path: &Path) -> Result<u16> {
    let value = value
        .as_integer()
        .ok_or_else(|| format_err!("config {} key '{}' must be an integer", path.display(), key))?;
    u16::try_from(value).map_err(|_| {
        format_err!(
            "config {} key '{}' must be a non-negative 16-bit integer",
            path.display(),
            key
        )
    })
}

fn main() -> Result<()> {
    check_nice()?;
    env_logger::init();
    let long_about = format!(
        "{}\n{}",
        "The SCM Daemon is a program to speed up and facilitate mercurial commands and extensions",
        "The SCM Daemon runs as a service, logging its operations directly into stdout, \
         and init systems like systemd or launchd will automatically handle everything else, \
         including startup, shutdown, logging redirection, lifecycle management etc.",
    );

    let matches = Command::new("SCM Daemon")
        .version("1.0.0")
        .about("The SCM Daemon is a program to speed up and facilitate mercurial commands and extensions")
        .long_about(long_about)
        .arg(
            Arg::new("config")
                .long("config")
                .value_name("FILE")
                .help("config file (toml format)")
                .required(true),
        )
        .arg(
            Arg::new("pidfile")
                .long("pidfile")
                .value_name("PATH")
                .help("specify path to pidfile"),
        )
        .get_matches();

    // write pidfile
    // do not rely on existence of this file to check if program running
    // std::process::id unstable feature for old compiler
    // so add #[cfg(target_os = "macos")] temporary
    #[cfg(target_os = "macos")]
    {
        if let Some(path) = matches.get_one::<String>("pidfile") {
            File::create(path)?.write_fmt(format_args!("{}", std::process::id()))?;
        }
    }

    // read required config path
    let configfile = matches
        .get_one::<String>("config")
        .expect("required by clap");

    info!("Reading Scm Daemon configuration from {}", configfile);

    // parse the toml config
    let config = read_config(configfile)?;

    // commit cloud part of the configuration
    let commitcloudconf = config.commitcloud.unwrap_or_default();

    let commitcloud_workspacesubscriber =
        CommitCloudWorkspaceSubscriberService::new(&commitcloudconf)?;
    let commitcloud_tcpreceiver = CommitCloudTcpReceiverService::new(
        commitcloudconf.tcp_receiver_port,
        commitcloud_workspacesubscriber.actions(),
    );

    // start services
    let commitcloud_tcpreceiver_handler = commitcloud_tcpreceiver.serve();
    let commitcloud_workspacesubscriber_handler = commitcloud_workspacesubscriber.serve()?;

    // Block until either service errors out.
    let (sender, receiver) = mpsc::channel();
    spawn_service_waiter(
        "commitcloud tcpreceiver",
        commitcloud_tcpreceiver_handler,
        sender.clone(),
    );
    spawn_service_waiter(
        "commitcloud workspace subscriber",
        commitcloud_workspacesubscriber_handler,
        sender,
    );
    receiver.recv().unwrap_or_else(|_| {
        Err(anyhow!(
            "all scm_daemon service waiters exited unexpectedly"
        ))
    })
}

fn spawn_service_waiter(
    name: &'static str,
    handle: thread::JoinHandle<Result<()>>,
    sender: mpsc::Sender<Result<()>>,
) {
    thread::spawn(move || {
        let _ = sender.send(match handle.join() {
            Ok(Ok(())) => Err(anyhow!("unexpected Ok() exit")).context(name),
            Ok(Err(err)) => Err(err).context(name),
            Err(_) => Err(anyhow!("{name} thread panicked")),
        });
    });
}

/// Refuse to run if nice is too high (i.e. process has low priority)
///
/// This is because the hg processes spawned by this daemon inherit the
/// priority, and they can be quite slow if run on low priority.
fn check_nice() -> Result<()> {
    #[cfg(unix)]
    {
        let nice = unsafe { libc::nice(0) };
        if nice > 0 {
            bail!("refuse to run on low priority (nice = {})", nice)
        }
    }

    Ok(())
}
