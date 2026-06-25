/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use anyhow::Error;
use anyhow::anyhow;
use cats::CatsSection;
use configmodel::ConfigExt;
use configmodel::convert::FromConfigValue;
use http_client::Encoding;
use http_client::HttpVersion;
use http_client::MinTransferSpeed;
use once_cell::sync::Lazy;
use parking_lot::RwLock;
use url::Url;

use crate::SaplingRemoteApi;
use crate::client::Client;
use crate::errors::ConfigError;
use crate::errors::SaplingRemoteApiError;

/// External function that constructs other kinds of `SaplingRemoteApi` from config.
static CUSTOM_BUILD_FUNCS: Lazy<
    RwLock<
        Vec<
            Box<
                dyn (Fn(
                        &dyn configmodel::Config,
                    )
                        -> Result<Option<Arc<dyn SaplingRemoteApi>>, SaplingRemoteApiError>)
                    + Send
                    + Sync
                    + 'static,
            >,
        >,
    >,
> = Lazy::new(Default::default);

/// Builder for creating new SaplingRemoteAPI clients.
pub struct Builder<'a> {
    config: &'a dyn configmodel::Config,
    repo_name: Option<String>,
    server_url: Option<Url>,
}

impl<'a> Builder<'a> {
    /// Populate a `Builder` from a Mercurial configuration.
    pub fn from_config(config: &'a dyn configmodel::Config) -> Result<Self, SaplingRemoteApiError> {
        let builder = Self {
            config,
            repo_name: None,
            server_url: None,
        };
        Ok(builder)
    }

    /// Configure repo name for client. This is only used by the Http Client.
    pub fn repo_name(mut self, repo_name: Option<impl ToString>) -> Self {
        self.repo_name = repo_name.map(|s| s.to_string());
        self
    }

    /// Configure server URL for client. This is only used by the Http Client.
    pub fn server_url(mut self, url: Option<Url>) -> Self {
        self.server_url = url;
        self
    }

    /// Build the client.
    pub fn build(self) -> Result<Arc<dyn SaplingRemoteApi>, SaplingRemoteApiError> {
        {
            // Hook in other SaplingRemoteAPI implementations such as eagerepo (used for tests).
            let funcs = CUSTOM_BUILD_FUNCS.read();
            for func in funcs.iter() {
                if let Some(client) = func(self.config)? {
                    return Ok(client);
                }
            }
        }
        let mut builder = if let Some(server_url) = self.server_url {
            HttpClientBuilder::from_config_with_url(self.config, server_url)?
        } else {
            HttpClientBuilder::from_config(self.config)?
        };

        if let Some(repo_name) = &self.repo_name {
            builder = builder.repo_name(repo_name);
        }

        Ok(Arc::new(builder.build()?))
    }

    /// Register a customized builder that can produce a non-HTTP `SaplingRemoteApi` from config.
    pub fn register_customize_build_func<F>(func: F)
    where
        F: (Fn(
                &dyn configmodel::Config,
            ) -> Result<Option<Arc<dyn SaplingRemoteApi>>, SaplingRemoteApiError>)
            + Send
            + Sync
            + 'static,
        F: Copy,
    {
        tracing::debug!(
            "registered {} to edenapi Builder",
            std::any::type_name::<F>()
        );
        CUSTOM_BUILD_FUNCS.write().push(Box::new(func))
    }
}

/// Builder for creating new HTTP SaplingRemoteAPI clients.
///
/// You probably want to use [`Builder`] instead.
#[derive(Debug, Default)]
pub struct HttpClientBuilder {
    repo_name: Option<String>,
    server_url: Option<Url>,
    headers: HashMap<String, String>,
    try_route_consistently: bool,
    augmented_trees: bool,
    max_commit_data_per_batch: Option<usize>,
    max_files_per_batch: Option<usize>,
    max_trees_per_batch: Option<usize>,
    max_history_per_batch: Option<usize>,
    max_path_history_per_batch: Option<usize>,
    max_location_to_hash_per_batch: Option<usize>,
    max_commit_mutations_per_batch: Option<usize>,
    max_commit_translate_id_per_batch: Option<usize>,
    max_concurrent_file_uploads: Option<usize>,
    min_batch_size: Option<usize>,
    timeout: Option<Duration>,
    connect_timeout: Option<Duration>,
    handler_timeouts: HashMap<String, Duration>,
    debug: bool,
    http_version: Option<HttpVersion>,
    log_dir: Option<PathBuf>,
    encoding: Option<Encoding>,
    min_transfer_speed: Option<MinTransferSpeed>,
    handler_min_transfer_speeds: HashMap<String, MinTransferSpeed>,
    max_retry_per_request: usize,
    http_config: http_client::Config,
}

impl HttpClientBuilder {
    pub fn new() -> Self {
        Default::default()
    }

    /// Build the HTTP client.
    pub fn build(self) -> Result<Client, SaplingRemoteApiError> {
        self.try_into().map(Client::with_config)
    }

    pub fn from_config_with_url(
        config: &dyn configmodel::Config,
        server_url: Url,
    ) -> Result<Self, SaplingRemoteApiError> {
        // XXX: Ideally, the repo name would be a required field, obtained from a `Repo` object from
        // the `clidispatch` crate. Unfortunately, not all callsites presently have access to a
        // populated `Repo` object, and it isn't trivial to just initialize one (requires a path to
        // the on-disk repo) or to plumb one through (which might not be possible for usage outside
        // of a Mercurial process, such as by EdenFS). For now, let's just allow setting the
        // reponame later via `repo_name` method.
        let mut repo_name = get_config::<String>(config, "remotefilelog", "reponame")?;
        if repo_name.as_deref() == Some("") {
            repo_name = None;
        }

        let mut headers = get_config::<String>(config, "edenapi", "headers")?
            .map(parse_headers)
            .transpose()
            .map_err(|e| ConfigError::Invalid("edenapi.headers".into(), e))?
            .unwrap_or_default();

        let ghes_auth_host =
            get_config::<String>(config, "edenapi", "ghes-auth-host")?.filter(|host| !host.is_empty());
        let ghes_hosts_path = get_config::<PathBuf>(config, "edenapi", "ghes-hosts-path")?;

        // Inject an Authy/GHES bearer token if no Authorization header is
        // already configured. Every token tier is gated on the request
        // authority (the server URL host) so that ambient credentials are
        // never attached to requests for unrelated hosts.
        if !headers.contains_key("Authorization") {
            if let Some(token) = resolve_ghes_bearer_token(
                server_url.host_str(),
                ghes_auth_host.as_deref(),
                ghes_hosts_path.as_deref(),
            ) {
                tracing::debug!("injecting Authorization: Bearer from Authy/GHES token source");
                headers.insert("Authorization".to_string(), format!("Bearer {}", token));
            }
        }

        let source = if std::env::current_exe()
            .ok()
            .and_then(|path| {
                path.file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.contains("edenfs"))
            })
            .unwrap_or_default()
        {
            "EdenFs"
        } else {
            "Sapling"
        };

        headers.insert(
            "User-Agent".to_string(),
            format!("{}/{}", source, version::VERSION),
        );

        let cats_section = CatsSection::from_config(&config, "cats");

        if let Ok(Some(cats)) = cats_section.get_cats_by_type(cats::CatTokenType::Forwarded) {
            headers.insert(cats_constants::X_FORWARDED_CATS_HEADER.to_string(), cats);
        }

        if let Ok(Some(auth_cats)) = cats_section.get_cats_by_type(cats::CatTokenType::Auth) {
            headers.insert(cats_constants::X_AUTH_CATS_HEADER.to_string(), auth_cats);
        }

        // edenapi.maxrequests is old name supported for transition to new name - can delete in future
        let max_requests = get_config(config, "edenapi", "max-concurrent-requests")?
            .or(get_config(config, "edenapi", "maxrequests")?);

        let max_requests_per_batch =
            get_config(config, "edenapi", "max-concurrent-requests-per-batch")?;

        let try_route_consistently =
            get_config(config, "edenapi", "try-route-consistently")?.unwrap_or_default();

        let augmented_trees = get_config(config, "edenapi", "augmented-trees")?.unwrap_or_default();

        let min_batch_size = get_config(config, "edenapi", "min-batch-size")?;
        let max_concurrent_file_uploads =
            get_config(config, "edenapi", "max-concurrent-file-uploads")?;
        let max_commit_data_per_batch = get_config(config, "edenapi", "maxcommitdata")?;
        let max_files_per_batch = get_config(config, "edenapi", "maxfiles")?;
        let max_trees_per_batch = get_config(config, "edenapi", "maxtrees")?;
        let max_history_per_batch = get_config(config, "edenapi", "maxhistory")?;
        let max_path_history_per_batch = get_config(config, "edenapi", "maxpathhistory")?;
        let max_location_to_hash_per_batch = get_config(config, "edenapi", "maxlocationtohash")?;
        let max_commit_mutations_per_batch = get_config(config, "edenapi", "maxcommitmutations")?;
        let max_commit_translate_id_per_batch =
            get_config(config, "edenapi", "maxcommittranslateid")?;

        let timeout: Option<Duration> = get_config(config, "edenapi", "timeout")?;
        let connect_timeout: Option<Duration> = get_config(config, "edenapi", "connect-timeout")?;

        let handler_timeouts: HashMap<String, Duration> = config
            .keys_prefixed("edenapi", "timeout.")
            .into_iter()
            .filter_map(
                |key| match get_config::<Duration>(config, "edenapi", &key) {
                    Err(err) => Some(Err(err)),
                    Ok(Some(value)) => Some(Ok((key.strip_prefix("timeout.")?.to_string(), value))),
                    Ok(None) => None,
                },
            )
            .collect::<Result<_, _>>()?;

        let debug = get_config(config, "edenapi", "debug")?.unwrap_or_default();
        let configured_http_version = get_config::<String>(config, "edenapi", "http-version")?;
        let http_version = configured_http_version
            .clone()
            .unwrap_or_else(|| "2".to_string());
        let http_version = Some(match http_version.as_str() {
            "1.1" => HttpVersion::V11,
            "2" => {
                if http_client::curl::Version::get().feature_http2() {
                    HttpVersion::V2
                } else if configured_http_version.is_some() {
                    // The user explicitly asked for HTTP/2 but libcurl was
                    // built without nghttp2; fail loudly instead of silently
                    // downgrading the connection.
                    return Err(SaplingRemoteApiError::BadConfig(ConfigError::Invalid(
                        "edenapi.http-version".into(),
                        anyhow!(
                            "HTTP/2 requested but libcurl was built without HTTP/2 (nghttp2) support"
                        ),
                    )));
                } else {
                    tracing::debug!(
                        "libcurl lacks HTTP/2 support; defaulting edenapi to HTTP/1.1"
                    );
                    HttpVersion::V11
                }
            }
            x => {
                return Err(SaplingRemoteApiError::BadConfig(ConfigError::Invalid(
                    "edenapi.http-version".into(),
                    anyhow!("invalid http version {}", x),
                )));
            }
        });
        let log_dir = get_config(config, "edenapi", "logdir")?;
        let encoding =
            get_config::<String>(config, "edenapi", "encoding")?.map(|s| Encoding::from(&*s));

        let low_speed_window: Duration = match get_config(config, "edenapi", "low-speed-window")? {
            Some(window) => window,
            None => {
                get_config(config, "edenapi", "low-speed-grace-period-seconds")?.unwrap_or_default()
            }
        };
        let min_transfer_speed =
            get_config::<u32>(config, "edenapi", "low-speed-min-bytes-per-second")?.map(
                |min_bytes_per_second| MinTransferSpeed {
                    min_bytes_per_second,
                    window: low_speed_window,
                },
            );

        let handler_min_transfer_speeds: HashMap<String, MinTransferSpeed> = config
            .keys_prefixed("edenapi", "low-speed-min-bytes-per-second.")
            .into_iter()
            .filter_map(|key| {
                let handler = key.strip_prefix("low-speed-min-bytes-per-second.")?;
                match get_config(config, "edenapi", &key) {
                    Err(err) => Some(Err(err)),
                    Ok(Some(value)) => Some(Ok((
                        handler.to_string(),
                        MinTransferSpeed {
                            min_bytes_per_second: value,
                            window: match get_config(
                                config,
                                "edenapi",
                                &format!("low-speed-window.{handler}"),
                            ) {
                                Err(err) => return Some(Err(err)),
                                Ok(Some(window)) => window,
                                Ok(None) => Duration::default(),
                            },
                        },
                    ))),
                    Ok(None) => None,
                }
            })
            .collect::<Result<_, _>>()?;

        let max_retry_per_request =
            get_config::<usize>(config, "edenapi", "max-retry-per-request")?.unwrap_or(3);

        let max_concurrent_streams =
            get_config::<usize>(config, "edenapi", "max-concurrent-streams")?;

        let mut http_config = hg_http::http_config(config, &server_url)?;
        http_config.verbose_stats |= debug;
        http_config.max_concurrent_requests = max_requests;
        http_config.max_concurrent_requests_per_batch = max_requests_per_batch;
        http_config.max_concurrent_streams = max_concurrent_streams;

        let builder = HttpClientBuilder {
            repo_name,
            server_url: Some(server_url),
            headers,
            try_route_consistently,
            augmented_trees,
            max_commit_data_per_batch,
            max_files_per_batch,
            max_trees_per_batch,
            max_history_per_batch,
            max_path_history_per_batch,
            max_location_to_hash_per_batch,
            max_commit_mutations_per_batch,
            max_commit_translate_id_per_batch,
            max_concurrent_file_uploads,
            min_batch_size,
            timeout,
            connect_timeout,
            handler_timeouts,
            debug,
            http_version,
            log_dir,
            encoding,
            min_transfer_speed,
            handler_min_transfer_speeds,
            max_retry_per_request,
            http_config,
        };

        tracing::debug!(?builder);
        Ok(builder)
    }

    /// Populate a `HttpClientBuilder` from a Mercurial configuration.
    pub fn from_config(config: &dyn configmodel::Config) -> Result<Self, SaplingRemoteApiError> {
        let server_url = get_required_config::<String>(config, "edenapi", "url")?
            .parse::<Url>()
            .map_err(|e| ConfigError::Invalid("edenapi.url".into(), e.into()))?;
        Self::from_config_with_url(config, server_url)
    }

    /// Set the repo name.
    pub fn repo_name(mut self, repo_name: &str) -> Self {
        self.repo_name = Some(repo_name.into());
        self
    }

    /// Set the server URL.
    pub fn server_url(mut self, url: Url) -> Self {
        self.server_url = Some(url);
        self
    }

    /// Extra HTTP headers that should be sent with each request.
    pub fn headers<T, K, V>(mut self, headers: T) -> Self
    where
        T: IntoIterator<Item = (K, V)>,
        K: ToString,
        V: ToString,
    {
        let headers = headers
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()));
        self.headers.extend(headers);
        self
    }

    /// Add an extra HTTP header that should be sent with each request.
    pub fn header(mut self, name: impl ToString, value: impl ToString) -> Self {
        self.headers.insert(name.to_string(), value.to_string());
        self
    }

    /// Maximum number of concurrent HTTP requests allowed.
    pub fn max_requests(mut self, size: Option<usize>) -> Self {
        self.http_config.max_concurrent_requests = size;
        self
    }

    /// Maximum number of keys per commit data request. Larger requests will be
    /// split up into concurrently-sent batches.
    pub fn max_commit_data_per_batch(mut self, size: Option<usize>) -> Self {
        self.max_commit_data_per_batch = size;
        self
    }

    /// Maximum number of keys per file request. Larger requests will be
    /// split up into concurrently-sent batches.
    pub fn max_files_per_batch(mut self, size: Option<usize>) -> Self {
        self.max_files_per_batch = size;
        self
    }

    /// Maximum number of concurrent file-content upload tasks.
    pub fn max_concurrent_file_uploads(mut self, size: Option<usize>) -> Self {
        self.max_concurrent_file_uploads = size;
        self
    }

    /// Maximum number of keys per tree request. Larger requests will be
    /// split up into concurrently-sent batches.
    pub fn max_trees_per_batch(mut self, size: Option<usize>) -> Self {
        self.max_trees_per_batch = size;
        self
    }

    /// Maximum number of keys per history request. Larger requests will be
    /// split up into concurrently-sent batches.
    pub fn max_history_per_batch(mut self, size: Option<usize>) -> Self {
        self.max_history_per_batch = size;
        self
    }

    /// Maximum number of paths per path_history request. Larger requests will be
    /// split up into concurrently-sent batches.
    pub fn max_path_history_per_batch(mut self, size: Option<usize>) -> Self {
        self.max_path_history_per_batch = size;
        self
    }

    /// Maximum number of locations per location to has request. Larger requests will be split up
    /// into concurrently-sent batches.
    pub fn max_location_to_hash_per_batch(mut self, size: Option<usize>) -> Self {
        self.max_location_to_hash_per_batch = size;
        self
    }

    /// Maximum number of retries per request.
    pub fn max_retry_per_request(mut self, max: usize) -> Self {
        self.max_retry_per_request = max;
        self
    }

    /// Timeout for HTTP requests sent by the client.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Set the HTTP version that the client should use.
    pub fn http_version(mut self, version: HttpVersion) -> Self {
        self.http_version = Some(version);
        self
    }

    /// If specified, the client will write a JSON version of every request
    /// it sends to the specified directory. This is primarily useful for
    /// debugging.
    pub fn log_dir(mut self, dir: impl AsRef<Path>) -> Self {
        self.log_dir = Some(dir.as_ref().into());
        self
    }

    /// If enabled, convert the user's client certificate from PEM to PKCS#12
    /// prior to use. This is required on platforms that do not natively support
    /// PEM certificates, such as Windows.
    pub fn convert_cert(mut self, enable: bool) -> Self {
        self.http_config.convert_cert = enable;
        self
    }

    /// Specify settings for the underlying HTTP client for non-Sapling
    /// edenapi clients.
    pub fn http_config(mut self, http_config: http_client::Config) -> Self {
        self.http_config = http_config;
        self
    }
}

fn get_config<T: FromConfigValue>(
    config: &dyn configmodel::Config,
    section: &str,
    name: &str,
) -> Result<Option<T>, ConfigError> {
    config
        .get_opt::<T>(section, name)
        .map_err(|e| ConfigError::Invalid(format!("{}.{}", section, name), e.into()))
}

fn get_required_config<T: FromConfigValue>(
    config: &dyn configmodel::Config,
    section: &str,
    name: &str,
) -> Result<T, ConfigError> {
    get_config::<T>(config, section, name)?
        .ok_or_else(|| ConfigError::Missing(format!("{}.{}", section, name)))
}

/// Configuration for a `Client`. Essentially has the same fields as a
/// `HttpClientBuilder`, but required fields are not optional and values have
/// been appropriately parsed and validated.
#[derive(Debug)]
pub(crate) struct Config {
    #[allow(dead_code)]
    pub(crate) repo_name: String,
    pub(crate) server_url: Url,
    pub(crate) headers: HashMap<String, String>,
    pub(crate) try_route_consistently: bool,
    pub(crate) augmented_trees: bool,
    pub(crate) max_commit_data_per_batch: Option<usize>,
    pub(crate) max_files_per_batch: Option<usize>,
    pub(crate) max_trees_per_batch: Option<usize>,
    pub(crate) max_history_per_batch: Option<usize>,
    pub(crate) max_path_history_per_batch: Option<usize>,
    pub(crate) max_location_to_hash_per_batch: Option<usize>,
    pub(crate) max_commit_mutations_per_batch: Option<usize>,
    pub(crate) max_commit_translate_id_per_batch: Option<usize>,
    pub(crate) max_concurrent_file_uploads: Option<usize>,
    pub(crate) min_batch_size: Option<usize>,
    pub(crate) connect_timeout: Option<Duration>,
    pub(crate) timeout: Option<Duration>,
    pub(crate) handler_timeouts: HashMap<String, Duration>,
    #[allow(dead_code)]
    pub(crate) debug: bool,
    pub(crate) http_version: Option<HttpVersion>,
    pub(crate) log_dir: Option<PathBuf>,
    pub(crate) encoding: Option<Encoding>,
    pub(crate) min_transfer_speed: Option<MinTransferSpeed>,
    pub(crate) handler_min_transfer_speeds: HashMap<String, MinTransferSpeed>,
    pub(crate) max_retry_per_request: usize,
    pub(crate) http_config: http_client::Config,
}

impl TryFrom<HttpClientBuilder> for Config {
    type Error = SaplingRemoteApiError;

    fn try_from(builder: HttpClientBuilder) -> Result<Self, Self::Error> {
        let HttpClientBuilder {
            repo_name,
            server_url,
            headers,
            try_route_consistently,
            augmented_trees,
            max_commit_data_per_batch,
            max_files_per_batch,
            max_trees_per_batch,
            max_history_per_batch,
            max_path_history_per_batch,
            max_location_to_hash_per_batch,
            max_commit_mutations_per_batch,
            max_commit_translate_id_per_batch,
            max_concurrent_file_uploads,
            min_batch_size,
            connect_timeout,
            timeout,
            handler_timeouts,
            debug,
            http_version,
            log_dir,
            encoding,
            min_transfer_speed,
            handler_min_transfer_speeds,
            max_retry_per_request,
            http_config,
        } = builder;

        // Check for missing required fields.
        let repo_name = repo_name.ok_or(ConfigError::Missing("remotefilelog.reponame".into()))?;
        let mut server_url = server_url.ok_or(ConfigError::Missing("edenapi.url".into()))?;

        // Ensure the base URL's path ends with a slash so that `Url::join`
        // won't strip the final path component.
        if !server_url.path().ends_with('/') {
            let path = format!("{}/", server_url.path());
            server_url.set_path(&path);
        }

        // Setting these to 0 is the same as None.
        let max_commit_data_per_batch = max_commit_data_per_batch.filter(|n| *n > 0);
        let max_files_per_batch = max_files_per_batch.filter(|n| *n > 0);
        let max_trees_per_batch = max_trees_per_batch.filter(|n| *n > 0);
        let max_history_per_batch = max_history_per_batch.filter(|n| *n > 0);
        let max_path_history_per_batch = max_path_history_per_batch.filter(|n| *n > 0);
        let max_concurrent_file_uploads = max_concurrent_file_uploads.filter(|n| *n > 0);

        Ok(Config {
            repo_name,
            server_url,
            headers,
            try_route_consistently,
            augmented_trees,
            max_commit_data_per_batch,
            max_files_per_batch,
            max_trees_per_batch,
            max_history_per_batch,
            max_path_history_per_batch,
            max_location_to_hash_per_batch,
            max_commit_mutations_per_batch,
            max_commit_translate_id_per_batch,
            max_concurrent_file_uploads,
            min_batch_size,
            connect_timeout,
            timeout,
            handler_timeouts,
            debug,
            http_version,
            log_dir,
            encoding,
            min_transfer_speed,
            handler_min_transfer_speeds,
            max_retry_per_request,
            http_config,
        })
    }
}

/// Parse headers from a JSON object.
fn parse_headers(headers: impl AsRef<str>) -> Result<HashMap<String, String>, Error> {
    serde_json::from_str(headers.as_ref())
        .context(format!("Not a valid JSON object: {:?}", headers.as_ref()))
}

/// Resolve a GHES-style bearer token for EdenAPI/SLAPI requests.
///
/// Every token tier is gated on the request authority (`request_host`):
///
/// - Ambient environment tokens (`NOUMENA_AUTHY_TOKEN`, `GH_ENTERPRISE_TOKEN`,
///   `GITHUB_ENTERPRISE_TOKEN`) are used only when `edenapi.ghes-auth-host` is
///   explicitly configured and exactly matches the request authority. Without
///   that explicit opt-in, ambient tokens are never attached to any host, so a
///   clone of `slapi+https://attacker.example/` cannot exfiltrate them.
/// - The GH CLI-compatible `hosts.yml` fallback only matches an entry keyed by
///   the exact request authority host. This intentionally never uses
///   github.com unless github.com is itself the request authority.
fn resolve_ghes_bearer_token(
    request_host: Option<&str>,
    configured_auth_host: Option<&str>,
    hosts_path: Option<&Path>,
) -> Option<String> {
    resolve_ghes_bearer_token_impl(
        request_host,
        configured_auth_host,
        hosts_path,
        token_from_enterprise_env(),
    )
}

/// Token resolution with the ambient environment token passed in explicitly
/// so the host gating is unit-testable without mutating process environment.
fn resolve_ghes_bearer_token_impl(
    request_host: Option<&str>,
    configured_auth_host: Option<&str>,
    hosts_path: Option<&Path>,
    env_token: Option<String>,
) -> Option<String> {
    let request_host = request_host?;
    let env_token = configured_auth_host
        .is_some_and(|auth_host| auth_host.eq_ignore_ascii_case(request_host))
        .then_some(env_token)
        .flatten();
    env_token.or_else(|| token_from_configured_gh_hosts(request_host, hosts_path))
}

fn token_from_enterprise_env() -> Option<String> {
    // Explicit Noumena/Authy authority token takes highest precedence.
    std::env::var("NOUMENA_AUTHY_TOKEN")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            std::env::var("GH_ENTERPRISE_TOKEN")
                .ok()
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            std::env::var("GITHUB_ENTERPRISE_TOKEN")
                .ok()
                .filter(|s| !s.is_empty())
        })
}

fn token_from_configured_gh_hosts(host: &str, configured_hosts_path: Option<&Path>) -> Option<String> {
    configured_hosts_path
        .and_then(|hosts_path| token_from_gh_hosts_path(host, hosts_path))
        .or_else(|| token_from_user_gh_hosts(host))
}

fn token_from_user_gh_hosts(host: &str) -> Option<String> {
    let home = std::env::var_os("HOME")?;
    let hosts_path = PathBuf::from(home).join(".config/gh/hosts.yml");
    token_from_gh_hosts_path(host, &hosts_path)
}

fn token_from_gh_hosts_path(host: &str, hosts_path: &Path) -> Option<String> {
    let contents = fs::read_to_string(hosts_path).ok()?;
    token_from_gh_hosts_yml(host, &contents)
}

fn token_from_gh_hosts_yml(host: &str, contents: &str) -> Option<String> {
    let mut in_host = false;
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let is_top_level = !line.starts_with(' ') && !line.starts_with('\t');
        if is_top_level {
            in_host = trimmed == format!("{host}:");
            continue;
        }
        if in_host {
            if let Some(value) = trimmed.strip_prefix("oauth_token:") {
                return Some(trim_yaml_scalar(value.trim())?);
            }
        }
    }
    None
}

fn trim_yaml_scalar(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if (value.starts_with('"') && value.ends_with('"'))
        || (value.starts_with('\'') && value.ends_with('\''))
    {
        return Some(value[1..value.len() - 1].to_string());
    }
    Some(value.to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn make_config(entries: Vec<(&str, &str)>) -> BTreeMap<String, String> {
        let mut base: Vec<(&str, &str)> = vec![
            ("edenapi.url", "https://example.com/edenapi"),
            ("remotefilelog.reponame", "testrepo"),
        ];
        base.extend(entries);
        base.into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn test_auth_cats_header_from_file() {
        let dir = std::env::temp_dir().join("test_auth_cats_header_from_file");
        std::fs::create_dir_all(&dir).unwrap();
        let cats_file = dir.join("cats_token");
        std::fs::write(
            &cats_file,
            r#"{"crypto_auth_tokens":"my-secret-cat-token"}"#,
        )
        .unwrap();

        let config = make_config(vec![
            ("cats.authentry.path", cats_file.to_str().unwrap()),
            ("cats.authentry.type", "auth"),
        ]);

        let builder = HttpClientBuilder::from_config(&config).unwrap();
        assert_eq!(
            builder
                .headers
                .get(cats_constants::X_AUTH_CATS_HEADER)
                .map(|s| s.as_str()),
            Some("my-secret-cat-token"),
        );

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_auth_cats_missing_file_no_header() {
        let config = make_config(vec![
            ("cats.authentry.path", "/nonexistent/path/to/cats_token"),
            ("cats.authentry.type", "auth"),
        ]);

        let builder = HttpClientBuilder::from_config(&config).unwrap();
        assert!(
            !builder
                .headers
                .contains_key(cats_constants::X_AUTH_CATS_HEADER)
        );
    }

    #[test]
    fn test_auth_cats_no_config_no_header() {
        let config = make_config(vec![]);

        let builder = HttpClientBuilder::from_config(&config).unwrap();
        assert!(
            !builder
                .headers
                .contains_key(cats_constants::X_AUTH_CATS_HEADER)
        );
    }

    #[test]
    fn test_gh_hosts_yml_token_exact_host() {
        let hosts = r#"
github.com:
    oauth_token: github-token
    user: octo
code.staging.noumena.com:
    user: testuser2
    oauth_token: ghp_local_testuser2_token
    git_protocol: https
"#;

        assert_eq!(
            token_from_gh_hosts_yml("code.staging.noumena.com", hosts).as_deref(),
            Some("ghp_local_testuser2_token")
        );
        assert_eq!(
            token_from_gh_hosts_yml("sl.code.staging.noumena.com", hosts),
            None
        );
        assert_eq!(
            token_from_gh_hosts_yml("missing.example.com", hosts),
            None
        );
    }

    #[test]
    fn test_gh_hosts_yml_token_strips_yaml_quotes() {
        let hosts = r#"
code.staging.noumena.com:
    oauth_token: "quoted-token"
"#;

        assert_eq!(
            token_from_gh_hosts_yml("code.staging.noumena.com", hosts).as_deref(),
            Some("quoted-token")
        );
    }

    #[test]
    fn test_env_token_attached_only_to_matching_configured_host() {
        // The request authority matches the explicitly configured GHES auth
        // host, so the ambient env token may be attached.
        assert_eq!(
            resolve_ghes_bearer_token_impl(
                Some("ghes.example.com"),
                Some("ghes.example.com"),
                None,
                Some("env-token".to_string()),
            )
            .as_deref(),
            Some("env-token")
        );

        // Host matching is case-insensitive (DNS names are).
        assert_eq!(
            resolve_ghes_bearer_token_impl(
                Some("GHES.Example.Com"),
                Some("ghes.example.com"),
                None,
                Some("env-token".to_string()),
            )
            .as_deref(),
            Some("env-token")
        );
    }

    #[test]
    fn test_env_token_not_attached_to_non_matching_host() {
        // The request goes to a different host than the configured GHES auth
        // host: the env token must NOT be attached.
        assert_eq!(
            resolve_ghes_bearer_token_impl(
                Some("attacker.example"),
                Some("ghes.example.com"),
                None,
                Some("env-token".to_string()),
            ),
            None
        );
    }

    #[test]
    fn test_env_token_without_configured_host_attached_nowhere() {
        // No explicit `edenapi.ghes-auth-host`: ambient env tokens are never
        // attached, regardless of the request authority.
        for request_host in ["ghes.example.com", "attacker.example", "github.com"] {
            assert_eq!(
                resolve_ghes_bearer_token_impl(
                    Some(request_host),
                    None,
                    None,
                    Some("env-token".to_string()),
                ),
                None,
                "env token must not be attached to {request_host} without a configured auth host"
            );
        }
    }

    #[test]
    fn test_hosts_yml_tier_keyed_to_exact_request_host() {
        let dir = std::env::temp_dir().join("test_hosts_yml_tier_keyed_to_exact_request_host");
        std::fs::create_dir_all(&dir).unwrap();
        let hosts_path = dir.join("hosts.yml");
        std::fs::write(
            &hosts_path,
            "ghes.example.com:\n    oauth_token: yml-token\n",
        )
        .unwrap();

        // Matching request authority gets the hosts.yml token.
        assert_eq!(
            resolve_ghes_bearer_token_impl(
                Some("ghes.example.com"),
                None,
                Some(hosts_path.as_path()),
                None,
            )
            .as_deref(),
            Some("yml-token")
        );

        // A different request authority gets nothing, even though a hosts.yml
        // entry exists for some other host.
        assert_eq!(
            resolve_ghes_bearer_token_impl(
                Some("attacker.example"),
                None,
                Some(hosts_path.as_path()),
                None,
            ),
            None
        );

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_builder_attaches_hosts_yml_token_only_for_request_host() {
        let dir =
            std::env::temp_dir().join("test_builder_attaches_hosts_yml_token_only_for_request_host");
        std::fs::create_dir_all(&dir).unwrap();
        let hosts_path = dir.join("hosts.yml");
        std::fs::write(&hosts_path, "example.com:\n    oauth_token: yml-token\n").unwrap();
        let hosts_path_str = hosts_path.to_str().unwrap();

        // `edenapi.url` host matches the hosts.yml entry: token attached.
        let config = make_config(vec![("edenapi.ghes-hosts-path", hosts_path_str)]);
        let builder = HttpClientBuilder::from_config(&config).unwrap();
        assert_eq!(
            builder.headers.get("Authorization").map(|s| s.as_str()),
            Some("Bearer yml-token"),
        );

        // `edenapi.url` host does not match the hosts.yml entry: no token.
        let mut config = make_config(vec![("edenapi.ghes-hosts-path", hosts_path_str)]);
        config.insert(
            "edenapi.url".to_string(),
            "https://attacker.example/edenapi".to_string(),
        );
        let builder = HttpClientBuilder::from_config(&config).unwrap();
        assert!(!builder.headers.contains_key("Authorization"));

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
