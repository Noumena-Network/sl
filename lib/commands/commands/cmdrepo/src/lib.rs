/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use std::env;
use std::io::Write;
use std::process::Command;

use anyhow::Context;
use async_runtime::block_unless_interrupted as block_on;
use clidispatch::ReqCtx;
use clidispatch::abort;
use clidispatch::abort_if;
use cmdutil::Result;
use cmdutil::define_flags;
use configmodel::Config;
use serde::Deserialize;
use serde::Serialize;
use url::Url;

const TOKEN_ENV_VARS: &[&str] = &[
    "SLAPI_TOKEN",
    "NCODE_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
    "GH_TOKEN",
    "GITHUB_TOKEN",
];

const USAGE: &str = "usage: sl repo <create|delete> [OPTIONS] OWNER/REPO";

#[derive(Default)]
struct CreateArgs {
    repo: String,
    server: Option<String>,
    public: bool,
    private: bool,
    clone: bool,
    eden: bool,
    destination: Option<String>,
    eden_backing_repo: Option<String>,
}

#[derive(Default)]
struct DeleteArgs {
    repo: String,
    server: Option<String>,
    yes: bool,
}

#[derive(Serialize)]
struct RepoLifecycleRequest<'a> {
    owner: &'a str,
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    visibility: Option<&'a str>,
}

#[derive(Deserialize)]
struct RepoLifecycleResponse {
    mononoke_repo_name: String,
    repository_id: i64,
    scm_type: String,
    lifecycle: String,
    source: Option<String>,
}

#[derive(Deserialize)]
struct RepoLifecycleError {
    message: String,
}

define_flags! {
    pub struct RepoOpts {
        #[args]
        args: Vec<String>,
    }
}

pub fn run(ctx: ReqCtx<RepoOpts>) -> Result<u8> {
    let mut args = ctx.opts.args.clone();
    let Some(subcommand) = pop_front(&mut args) else {
        print_help(&ctx)?;
        return Ok(0);
    };

    match subcommand.as_str() {
        "create" => run_create(ctx, parse_create_args(args)?)?,
        "delete" => run_delete(ctx, parse_delete_args(args)?)?,
        "help" | "--help" | "-h" => print_help(&ctx)?,
        other => abort!("unknown repo subcommand: {other}\n{USAGE}"),
    }

    Ok(0)
}

fn run_create(ctx: ReqCtx<RepoOpts>, args: CreateArgs) -> Result<()> {
    abort_if!(args.public && args.private, "cannot specify both --public and --private");
    abort_if!(args.eden && !args.clone, "--eden requires --clone");
    abort_if!(args.destination.is_some() && !args.clone, "--destination requires --clone");
    abort_if!(
        args.eden_backing_repo.is_some() && !args.eden,
        "--eden-backing-repo requires --eden"
    );

    let (owner, name) = parse_repo_slug(&args.repo)?;
    let server = resolve_server(ctx.config().as_ref(), args.server.as_deref())?;
    let visibility = if args.public { "public" } else { "private" };
    let response = lifecycle_request(
        &server,
        "repo/create",
        &RepoLifecycleRequest {
            owner,
            name,
            visibility: Some(visibility),
        },
    )?;

    let mut out = ctx.io().output();
    writeln!(
        out,
        "created {} repository {} (id={})",
        response.scm_type, response.mononoke_repo_name, response.repository_id
    )?;
    if let Some(source) = &response.source {
        writeln!(out, "source = {source}")?;
    }

    if args.clone {
        let destination = args.destination.as_deref().unwrap_or(name);
        let Some(source) = response.source.as_deref() else {
            abort!("SLAPI response did not include a clone source URL");
        };
        run_clone(ctx.config().as_ref(), source, destination, &args)?;
    }

    Ok(())
}

fn run_delete(ctx: ReqCtx<RepoOpts>, args: DeleteArgs) -> Result<()> {
    abort_if!(
        !args.yes,
        "refusing to delete repository without --yes"
    );

    let (owner, name) = parse_repo_slug(&args.repo)?;
    let server = resolve_server(ctx.config().as_ref(), args.server.as_deref())?;
    let response = lifecycle_request(
        &server,
        "repo/delete",
        &RepoLifecycleRequest {
            owner,
            name,
            visibility: None,
        },
    )?;

    writeln!(
        ctx.io().output(),
        "deleted {} repository {} (id={}, lifecycle={})",
        response.scm_type, response.mononoke_repo_name, response.repository_id, response.lifecycle
    )?;
    Ok(())
}

fn parse_create_args(args: Vec<String>) -> Result<CreateArgs> {
    let mut parsed = CreateArgs::default();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        if let Some(value) = arg.strip_prefix("--server=") {
            parsed.server = Some(non_empty_value("--server", value)?);
        } else if arg == "--server" {
            parsed.server = Some(next_value("--server", &mut iter)?);
        } else if arg == "--public" {
            parsed.public = true;
        } else if arg == "--private" {
            parsed.private = true;
        } else if arg == "--clone" {
            parsed.clone = true;
        } else if arg == "--eden" {
            parsed.eden = true;
        } else if let Some(value) = arg.strip_prefix("--destination=") {
            parsed.destination = Some(non_empty_value("--destination", value)?);
        } else if arg == "--destination" {
            parsed.destination = Some(next_value("--destination", &mut iter)?);
        } else if let Some(value) = arg.strip_prefix("--eden-backing-repo=") {
            parsed.eden_backing_repo = Some(non_empty_value("--eden-backing-repo", value)?);
        } else if arg == "--eden-backing-repo" {
            parsed.eden_backing_repo = Some(next_value("--eden-backing-repo", &mut iter)?);
        } else if matches!(arg.as_str(), "help" | "--help" | "-h") {
            abort!("usage: sl repo create [--server URL] [--public|--private] [--clone [--eden] [--destination DIR] [--eden-backing-repo PATH]] OWNER/REPO");
        } else if arg.starts_with('-') {
            abort!("unknown repo create option: {arg}");
        } else if parsed.repo.is_empty() {
            parsed.repo = arg;
        } else {
            abort!("unexpected repo create argument: {arg}");
        }
    }
    abort_if!(parsed.repo.is_empty(), "missing repository\n{USAGE}");
    Ok(parsed)
}

fn parse_delete_args(args: Vec<String>) -> Result<DeleteArgs> {
    let mut parsed = DeleteArgs::default();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        if let Some(value) = arg.strip_prefix("--server=") {
            parsed.server = Some(non_empty_value("--server", value)?);
        } else if arg == "--server" {
            parsed.server = Some(next_value("--server", &mut iter)?);
        } else if arg == "--yes" {
            parsed.yes = true;
        } else if matches!(arg.as_str(), "help" | "--help" | "-h") {
            abort!("usage: sl repo delete [--server URL] --yes OWNER/REPO");
        } else if arg.starts_with('-') {
            abort!("unknown repo delete option: {arg}");
        } else if parsed.repo.is_empty() {
            parsed.repo = arg;
        } else {
            abort!("unexpected repo delete argument: {arg}");
        }
    }
    abort_if!(parsed.repo.is_empty(), "missing repository\n{USAGE}");
    Ok(parsed)
}

fn parse_repo_slug(repo: &str) -> Result<(&str, &str)> {
    let Some((owner, name)) = repo.split_once('/') else {
        abort!("invalid repository `{repo}`\nexpected OWNER/REPO");
    };
    abort_if!(
        owner.is_empty() || name.is_empty() || name.contains('/'),
        "invalid repository `{repo}`\nexpected OWNER/REPO"
    );
    Ok((owner, name))
}

fn resolve_server(config: &dyn Config, server: Option<&str>) -> Result<String> {
    if let Some(server) = server.filter(|server| !server.trim().is_empty()) {
        return normalize_server_url(server);
    }
    for env_name in ["SLAPI_URL", "NCODE_SLAPI_URL"] {
        if let Ok(server) = env::var(env_name)
            && !server.trim().is_empty()
        {
            return normalize_server_url(&server);
        }
    }
    if let Some(server) = config
        .get("slapi", "url")
        .or_else(|| config.get("edenapi", "url"))
        .filter(|server| !server.as_ref().trim().is_empty())
    {
        return normalize_server_url(server.as_ref());
    }
    abort!("missing SLAPI server URL\nhint: pass --server https://sl.code.staging.noumena.com/edenapi or configure slapi.url");
}

fn normalize_server_url(server: &str) -> Result<String> {
    let parsed = Url::parse(server).with_context(|| format!("invalid SLAPI server URL `{server}`"))?;
    let scheme = match parsed.scheme() {
        "slapi" | "slapi+https" => "https",
        "slapi+http" => "http",
        "https" => "https",
        "http" => "http",
        scheme => abort!("unsupported SLAPI server URL scheme `{scheme}`\nhint: expected http, https, slapi, slapi+http, or slapi+https"),
    };
    let host = parsed
        .host_str()
        .ok_or_else(|| anyhow::anyhow!("invalid SLAPI server URL `{server}`: missing host"))?;
    let mut out = format!("{scheme}://{host}");
    if let Some(port) = parsed.port() {
        out.push(':');
        out.push_str(&port.to_string());
    }
    let mut path = parsed.path().trim_end_matches('/');
    if path.is_empty() || parsed.scheme().starts_with("slapi") {
        path = "/edenapi";
    }
    out.push_str(path);
    Ok(out)
}

fn lifecycle_request(
    server: &str,
    path: &str,
    request: &RepoLifecycleRequest<'_>,
) -> Result<RepoLifecycleResponse> {
    let token = token_from_env().ok_or_else(|| {
        anyhow::anyhow!(
            "missing SLAPI auth token\nhint: set SLAPI_TOKEN, NCODE_TOKEN, GH_ENTERPRISE_TOKEN, GITHUB_ENTERPRISE_TOKEN, GH_TOKEN, or GITHUB_TOKEN"
        )
    })?;
    let url = format!("{}/{}", server.trim_end_matches('/'), path);
    let hostname = env::var("HOSTNAME").unwrap_or_else(|_| "unknown".to_owned());
    let client_info = serde_json::json!({
        "hostname": hostname,
        "tw_job": env::var("TW_JOB").unwrap_or_else(|_| "manual".to_owned()),
        "sandcastle_nonce": env::var("SANDCASTLE_NONCE").unwrap_or_else(|_| "sl-repo-lifecycle".to_owned()),
    })
    .to_string();
    let forwarded_host = server_host_header(&url)?;
    let forwarded_proto = server_forwarded_proto(&url)?;

    let response = block_on(async {
        reqwest::Client::new()
            .post(&url)
            .bearer_auth(token)
            .header(reqwest::header::ACCEPT, "application/json")
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header("x-forwarded-host", forwarded_host)
            .header("x-forwarded-proto", forwarded_proto)
            .header("X-Client-Info", client_info)
            .json(request)
            .send()
            .await
    })?
    .with_context(|| format!("failed to call {url}"))?;

    let status = response.status();
    let body = block_on(async { response.text().await })?
        .with_context(|| format!("failed to read {url} response"))?;
    if !status.is_success() {
        let message = serde_json::from_str::<RepoLifecycleError>(&body)
            .map(|error| error.message)
            .unwrap_or(body);
        abort!("{url} returned {status}: {message}");
    }

    if status == reqwest::StatusCode::NO_CONTENT || body.trim().is_empty() {
        return Ok(RepoLifecycleResponse {
            mononoke_repo_name: format!("{}/{}", request.owner, request.name),
            repository_id: 0,
            scm_type: "sl".to_owned(),
            lifecycle: "deleted".to_owned(),
            source: None,
        });
    }

    serde_json::from_str(&body).with_context(|| format!("failed to parse {url} response"))
}

fn server_host_header(url: &str) -> Result<String> {
    let parsed = Url::parse(url).with_context(|| format!("invalid SLAPI request URL `{url}`"))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| anyhow::anyhow!("invalid SLAPI request URL `{url}`: missing host"))?;
    Ok(match parsed.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    })
}

fn server_forwarded_proto(url: &str) -> Result<&'static str> {
    let parsed = Url::parse(url).with_context(|| format!("invalid SLAPI request URL `{url}`"))?;
    Ok(match parsed.scheme() {
        "https" => "https",
        _ => "http",
    })
}

fn token_from_env() -> Option<String> {
    TOKEN_ENV_VARS.iter().find_map(|name| {
        env::var(name)
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    })
}

fn run_clone(config: &dyn Config, source: &str, destination: &str, args: &CreateArgs) -> Result<()> {
    let exe = env::current_exe().context("failed to locate current sl executable")?;
    let mut command = Command::new(exe);
    if args.eden {
        command.arg("--config").arg("clone.use-rust=True");
        push_config_if_present(&mut command, config, "edenfs", "command");
        push_config_if_present(&mut command, config, "experimental", "rust-clone-updaterev");
    }
    command.arg("clone");
    if args.eden {
        command.arg("--eden");
        if let Some(backing_repo) = &args.eden_backing_repo {
            command.arg("--eden-backing-repo").arg(backing_repo);
        }
    }
    command.arg(source).arg(destination);
    let status = command.status().context("failed to run sl clone")?;
    abort_if!(
        !status.success(),
        "sl clone exited with status {}",
        status.code().unwrap_or(1)
    );
    Ok(())
}

fn push_config_if_present(command: &mut Command, config: &dyn Config, section: &str, key: &str) {
    if let Some(value) = config.get(section, key) {
        command
            .arg("--config")
            .arg(format!("{section}.{key}={}", value.as_ref()));
    }
}

fn next_value(flag: &str, iter: &mut impl Iterator<Item = String>) -> Result<String> {
    let Some(value) = iter.next() else {
        abort!("{flag} requires a value");
    };
    non_empty_value(flag, &value)
}

fn non_empty_value(flag: &str, value: &str) -> Result<String> {
    let value = value.trim();
    abort_if!(value.is_empty(), "{flag} requires a non-empty value");
    Ok(value.to_owned())
}

fn pop_front(args: &mut Vec<String>) -> Option<String> {
    if args.is_empty() {
        None
    } else {
        Some(args.remove(0))
    }
}

fn print_help(ctx: &ReqCtx<RepoOpts>) -> Result<()> {
    writeln!(
        ctx.io().output(),
        "manage native SLAPI repositories\n\n{USAGE}\n\nsubcommands:\n  create  create a native SLAPI repository\n  delete  delete a native SLAPI repository"
    )?;
    Ok(())
}

pub fn aliases() -> &'static str {
    "repo"
}

pub fn doc() -> &'static str {
    "manage native SLAPI repositories"
}

pub fn synopsis() -> Option<&'static str> {
    Some("<create|delete> [OPTIONS] OWNER/REPO")
}
