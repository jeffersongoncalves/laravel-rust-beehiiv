//! beehiiv API v2 client for Laravel for Rust: publications, subscriptions, posts, segments,
//! automations and the referral program.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::Value;

/// Package config, read from `BEEHIIV_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeehiivConfig {
    /// `BEEHIIV_API_URL`, default `https://api.beehiiv.com/v2`.
    pub api_url: String,
    /// `BEEHIIV_API_KEY`, sent as a bearer token.
    pub api_key: String,
    /// `BEEHIIV_PUBLICATION_ID`: the publication calls use unless given another.
    pub publication_id: Option<String>,
    /// Page size of list calls. `BEEHIIV_DEFAULT_LIMIT`, default 10.
    pub default_limit: u32,
}

impl Default for BeehiivConfig {
    fn default() -> Self {
        Self {
            api_url: "https://api.beehiiv.com/v2".into(),
            api_key: String::new(),
            publication_id: None,
            default_limit: 10,
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum BeehiivError {
    /// A required argument (or the publication id) is missing; nothing was sent.
    InvalidArgument(&'static str),
    /// beehiiv refused the call: its `message` (or first error's `title`), the HTTP status and the
    /// whole JSON body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for BeehiivError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(message) => f.write_str(message),
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "beehiiv request failed: {error}"),
        }
    }
}

impl std::error::Error for BeehiivError {}

pub type Result<T> = std::result::Result<T, BeehiivError>;

/// Query string pairs (filters, paging).
pub type Query<'a> = &'a [(&'a str, String)];

/// beehiiv API v2 client.
#[derive(Debug, Clone, Default)]
pub struct Beehiiv {
    config: BeehiivConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Beehiiv {
    #[must_use]
    pub fn new(config: BeehiivConfig) -> Self {
        Self { config }
    }

    /// A client for another publication.
    #[must_use]
    pub fn publication(&self, id: impl Into<String>) -> Self {
        let mut config = self.config.clone();
        config.publication_id = Some(id.into());
        Self { config }
    }

    fn http(&self) -> PendingRequest {
        PendingRequest::new()
            .base_url(self.config.api_url.trim_end_matches('/'))
            .accept_json()
            .token(&self.config.api_key)
    }

    async fn send(request: PendingRequest) -> Result<Value> {
        let response = request.send().await.map_err(BeehiivError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["message"]
                .as_str()
                .or_else(|| body["errors"][0]["title"].as_str())
                .map_or_else(
                    || format!("beehiiv API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(BeehiivError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, query: Query<'_>) -> Result<Value> {
        Self::send(self.http().get(path).query(query.to_vec())).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        Self::send(self.http().post(path).json(body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> Result<Value> {
        Self::send(self.http().put(path).json(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value> {
        Self::send(self.http().delete(path)).await
    }

    /// `/publications/<id><suffix>`.
    fn path(&self, suffix: &str) -> Result<String> {
        let id = self
            .config
            .publication_id
            .as_deref()
            .filter(|id| !id.is_empty())
            .ok_or(BeehiivError::InvalidArgument(
                "A publication ID is required. Use .publication(id) or set BEEHIIV_PUBLICATION_ID.",
            ))?;
        Ok(format!("/publications/{id}{suffix}"))
    }

    /// `limit` (default `default_limit`), then `filters`; a filter named `limit` replaces it.
    fn page<'a>(&self, filters: Query<'a>) -> Vec<(&'a str, String)> {
        let mut query = Vec::new();
        if !filters.iter().any(|(k, _)| *k == "limit") {
            query.push(("limit", self.config.default_limit.to_string()));
        }
        query.extend(filters.iter().cloned());
        query
    }

    /// Every publication the key can see.
    pub async fn publications(&self) -> Result<Value> {
        self.get("/publications", &[]).await
    }

    /// The current publication.
    pub async fn current_publication(&self) -> Result<Value> {
        self.get(&self.path("")?, &[]).await
    }

    #[must_use]
    pub const fn subscriptions(&self) -> Subscriptions<'_> {
        Subscriptions(self)
    }

    #[must_use]
    pub const fn posts(&self) -> Posts<'_> {
        Posts(self)
    }

    pub async fn segments(&self) -> Result<Value> {
        self.get(&self.path("/segments")?, &[]).await
    }

    pub async fn segment(&self, id: &str) -> Result<Value> {
        self.get(&self.path(&format!("/segments/{id}"))?, &[]).await
    }

    pub async fn automations(&self) -> Result<Value> {
        self.get(&self.path("/automations")?, &[]).await
    }

    pub async fn automation(&self, id: &str) -> Result<Value> {
        self.get(&self.path(&format!("/automations/{id}"))?, &[])
            .await
    }

    pub async fn referral_program(&self) -> Result<Value> {
        self.get(&self.path("/referral_program")?, &[]).await
    }
}

fn require(value: &Value, key: &str, message: &'static str) -> Result<()> {
    match &value[key] {
        Value::String(s) if !s.is_empty() => Ok(()),
        Value::Null | Value::String(_) => Err(BeehiivError::InvalidArgument(message)),
        _ => Ok(()),
    }
}

/// Subscriptions. Filters: `email`, `status`, `tier`, `cursor`, `expand[]`, `limit`.
pub struct Subscriptions<'a>(&'a Beehiiv);

#[allow(clippy::missing_errors_doc)]
impl Subscriptions<'_> {
    pub async fn list(&self, filters: Query<'_>) -> Result<Value> {
        let path = self.0.path("/subscriptions")?;
        self.0.get(&path, &self.0.page(filters)).await
    }

    pub async fn get(&self, id: &str) -> Result<Value> {
        self.0
            .get(&self.0.path(&format!("/subscriptions/{id}"))?, &[])
            .await
    }

    /// `attributes` needs `email`; e.g. `{"email": .., "reactivate_existing": true, "send_welcome_email": true}`.
    pub async fn create(&self, attributes: Value) -> Result<Value> {
        require(&attributes, "email", "The \"email\" attribute is required.")?;
        self.0
            .post(&self.0.path("/subscriptions")?, attributes)
            .await
    }

    pub async fn update(&self, id: &str, attributes: Value) -> Result<Value> {
        self.0
            .put(&self.0.path(&format!("/subscriptions/{id}"))?, attributes)
            .await
    }

    pub async fn delete(&self, id: &str) -> Result<Value> {
        self.0
            .delete(&self.0.path(&format!("/subscriptions/{id}"))?)
            .await
    }
}

/// Posts. Filters: `status`, `cursor`, `limit`.
pub struct Posts<'a>(&'a Beehiiv);

#[allow(clippy::missing_errors_doc)]
impl Posts<'_> {
    pub async fn list(&self, filters: Query<'_>) -> Result<Value> {
        let path = self.0.path("/posts")?;
        self.0.get(&path, &self.0.page(filters)).await
    }

    pub async fn get(&self, id: &str) -> Result<Value> {
        self.0
            .get(&self.0.path(&format!("/posts/{id}"))?, &[])
            .await
    }

    /// `attributes` needs `title`.
    pub async fn create(&self, attributes: Value) -> Result<Value> {
        require(&attributes, "title", "The \"title\" attribute is required.")?;
        self.0.post(&self.0.path("/posts")?, attributes).await
    }

    pub async fn delete(&self, id: &str) -> Result<Value> {
        self.0.delete(&self.0.path(&format!("/posts/{id}"))?).await
    }
}

/// Reads `BEEHIIV_*` and registers a shared [`Beehiiv`] (`Inject<Beehiiv>`).
pub struct BeehiivServiceProvider;

impl ServiceProvider for BeehiivServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = BeehiivConfig::default();
        let filled = |key: &str| env.get::<String>(key).filter(|v| !v.is_empty());
        config.set(BeehiivConfig {
            api_url: filled("BEEHIIV_API_URL").unwrap_or(defaults.api_url),
            api_key: filled("BEEHIIV_API_KEY").unwrap_or_default(),
            publication_id: filled("BEEHIIV_PUBLICATION_ID"),
            default_limit: env
                .get("BEEHIIV_DEFAULT_LIMIT")
                .unwrap_or(defaults.default_limit),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<BeehiivConfig>().clone();
        app.instance(Beehiiv::new(config));
    }
}
