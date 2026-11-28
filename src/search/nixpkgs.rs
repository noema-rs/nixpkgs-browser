use std::collections::HashMap;

use anyhow::{Context, Result, anyhow};
use async_trait::async_trait;
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

use super::{Package, SearchProvider};

#[derive(Clone)]
pub struct NixpkgsProvider {
    client: reqwest::Client,
    username: String,
    password: String,
    /// Highest live Elasticsearch schema for each NixOS channel.
    schemas: HashMap<String, u32>,
    channels: Vec<String>,
}

impl NixpkgsProvider {
    pub fn new() -> Result<Self> {
        let username =
            std::env::var("NIXSCOPE_ES_USER").unwrap_or_else(|_| "aWVSALXpZv".to_owned());

        let password = std::env::var("NIXSCOPE_ES_PASS")
            .unwrap_or_else(|_| "X8gPHnzL52wFEekuxsfQ9cSh".to_owned());

        let client = reqwest::Client::builder()
            .user_agent(concat!("nixscope/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(15))
            .build()?;

        let schemas = fallback_schemas();
        let channels = ordered_channels(&schemas);

        Ok(Self {
            client,
            username,
            password,
            schemas,
            channels,
        })
    }

    /// Replace the built-in channel list with the indexes currently published
    /// by search.nixos.org. Keeps the built-in list when the catalog is unreachable.
    pub async fn load() -> Result<Self> {
        let mut provider = Self::new()?;

        match provider.fetch_schemas().await {
            Ok(schemas) if !schemas.is_empty() => {
                provider.channels = ordered_channels(&schemas);
                provider.schemas = schemas;
            }
            _ => {}
        }

        Ok(provider)
    }

    pub fn channels(&self) -> Vec<String> {
        self.channels.clone()
    }

    fn schema_for(&self, channel: &str) -> u32 {
        self.schemas.get(channel).copied().unwrap_or(53)
    }

    async fn fetch_schemas(&self) -> Result<HashMap<String, u32>> {
        let response = self
            .client
            .get("https://search.nixos.org/backend/_cat/aliases?format=json&h=alias")
            .basic_auth(&self.username, Some(&self.password))
            .send()
            .await
            .context("Could not list search.nixos.org indexes")?
            .error_for_status()
            .context("Search catalog returned an error")?;

        let records: Vec<AliasRecord> = response.json().await.context("Invalid search catalog")?;

        let mut schemas = HashMap::new();

        for record in records {
            if let Some((schema, channel)) = parse_nixos_alias(&record.alias) {
                schemas
                    .entry(channel)
                    .and_modify(|current: &mut u32| *current = (*current).max(schema))
                    .or_insert(schema);
            }
        }

        Ok(schemas)
    }
}

#[derive(Deserialize)]
struct AliasRecord {
    alias: String,
}

fn fallback_schemas() -> HashMap<String, u32> {
    HashMap::from([
        ("unstable".to_owned(), 53),
        ("26.05".to_owned(), 53),
        ("25.11".to_owned(), 48),
    ])
}

fn ordered_channels(schemas: &HashMap<String, u32>) -> Vec<String> {
    let mut channels: Vec<String> = schemas.keys().cloned().collect();
    channels.sort_by_key(|name| channel_rank(name));
    channels
}

fn channel_rank(name: &str) -> (u8, i32) {
    if name == "unstable" {
        (0, 0)
    } else {
        let version = name.replace('.', "").parse::<i32>().unwrap_or(0);
        (1, -version)
    }
}

/// `latest-53-nixos-unstable` or `latest-48-nixos-25.11`.
fn parse_nixos_alias(alias: &str) -> Option<(u32, String)> {
    let rest = alias.strip_prefix("latest-")?;
    let (schema, channel) = rest.split_once("-nixos-")?;
    let schema = schema.parse().ok()?;

    if channel == "unstable" || is_release(channel) {
        Some((schema, channel.to_owned()))
    } else {
        None
    }
}

fn is_release(channel: &str) -> bool {
    let mut parts = channel.split('.');

    match (parts.next(), parts.next(), parts.next()) {
        (Some(year), Some(month), None) => {
            year.len() == 2
                && month.len() == 2
                && year.chars().all(|c| c.is_ascii_digit())
                && month.chars().all(|c| c.is_ascii_digit())
        }
        _ => false,
    }
}

fn null_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

fn null_vec<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Deserialize)]
struct SearchResponse {
    hits: Hits,
}

#[derive(Deserialize)]
struct Hits {
    hits: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    #[serde(rename = "_source")]
    source: PackageDocument,
}

#[derive(Default, Deserialize)]
struct PackageDocument {
    #[serde(default, deserialize_with = "null_string")]
    package_attr_name: String,

    #[serde(default, deserialize_with = "null_string")]
    package_pname: String,

    #[serde(default, deserialize_with = "null_string")]
    package_version: String,

    #[serde(default, deserialize_with = "null_string")]
    package_pversion: String,

    #[serde(default, deserialize_with = "null_string")]
    package_description: String,

    #[serde(
        default,
        rename = "package_longDescription",
        deserialize_with = "null_string"
    )]
    package_long_description: String,

    #[serde(default, deserialize_with = "null_vec")]
    package_programs: Vec<String>,

    #[serde(default)]
    package_homepage: Value,

    #[serde(default, deserialize_with = "null_vec")]
    package_license_set: Vec<Value>,
}

impl PackageDocument {
    fn into_package(self) -> Package {
        let name = if self.package_attr_name.is_empty() {
            self.package_pname
        } else {
            self.package_attr_name
        };

        let version = if self.package_pversion.is_empty() {
            self.package_version
        } else {
            self.package_pversion
        };

        let homepage = match self.package_homepage {
            Value::String(value) => value,
            Value::Array(values) => values
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", "),
            _ => String::new(),
        };

        let license = self
            .package_license_set
            .iter()
            .filter_map(|value| {
                value
                    .as_str()
                    .or_else(|| value.get("fullName")?.as_str())
                    .or_else(|| value.get("spdxId")?.as_str())
            })
            .collect::<Vec<_>>()
            .join(", ");

        Package {
            name,
            version,
            description: self.package_description,
            long_description: self.package_long_description,
            homepage,
            license,
            programs: self.package_programs,
        }
    }
}

#[async_trait]
impl SearchProvider for NixpkgsProvider {
    async fn search(&self, query: &str, channel: &str) -> Result<Vec<Package>> {
        let schema = self.schema_for(channel);
        let url =
            format!("https://search.nixos.org/backend/latest-{schema}-nixos-{channel}/_search");

        let payload = json!({
            "from": 0,
            "size": 50,
            "query": {
                "bool": {
                    "filter": [
                        {
                            "term": {
                                "type": {
                                    "value": "package"
                                }
                            }
                        }
                    ],
                    "must": [
                        {
                            "dis_max": {
                                "tie_breaker": 0.7,
                                "queries": [
                                    {
                                        "multi_match": {
                                            "type": "cross_fields",
                                            "query": query,
                                            "analyzer": "whitespace",
                                            "operator": "and",
                                            "fields": [
                                                "package_attr_name^9",
                                                "package_attr_name.*^5.4",
                                                "package_pname^6",
                                                "package_pname.*^3.6",
                                                "package_description^1.3",
                                                "package_longDescription^1"
                                            ]
                                        }
                                    },
                                    {
                                        "multi_match": {
                                            "type": "best_fields",
                                            "query": query,
                                            "analyzer": "whitespace",
                                            "operator": "and",
                                            "fields": ["package_programs^7.5"],
                                            "fuzziness": 1
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        });

        let response = self
            .client
            .post(url)
            .basic_auth(&self.username, Some(&self.password))
            .json(&payload)
            .send()
            .await
            .context("Could not reach search.nixos.org")?;

        let status = response.status();

        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();

            return Err(anyhow!("Search backend returned HTTP {status}: {body}"));
        }

        let response: SearchResponse = response.json().await.context("Invalid search response")?;

        Ok(response
            .hits
            .hits
            .into_iter()
            .map(|hit| hit.source.into_package())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_live_index_aliases() {
        assert_eq!(
            parse_nixos_alias("latest-53-nixos-unstable"),
            Some((53, "unstable".into()))
        );
        assert_eq!(
            parse_nixos_alias("latest-48-nixos-25.11"),
            Some((48, "25.11".into()))
        );
        assert_eq!(parse_nixos_alias("latest-53-images"), None);
        assert_eq!(parse_nixos_alias(".kibana"), None);
    }

    #[test]
    fn accepts_null_package_fields() {
        let document: PackageDocument = serde_json::from_str(
            r#"{
                "package_attr_name": "ripgrep",
                "package_pversion": "15.2.0",
                "package_description": null,
                "package_longDescription": null,
                "package_programs": null,
                "package_homepage": ["https://github.com/BurntSushi/ripgrep"],
                "package_license_set": ["Unlicense"]
            }"#,
        )
        .unwrap();

        let package = document.into_package();
        assert_eq!(package.name, "ripgrep");
        assert_eq!(package.version, "15.2.0");
        assert!(package.description.is_empty());
        assert_eq!(package.homepage, "https://github.com/BurntSushi/ripgrep");
        assert_eq!(package.license, "Unlicense");
    }

    #[tokio::test]
    async fn finds_ripgrep_on_live_channels() {
        let provider = NixpkgsProvider::load().await.unwrap();
        assert!(
            provider
                .channels()
                .iter()
                .any(|channel| channel == "unstable"),
            "channels: {:?}",
            provider.channels()
        );

        let packages = provider.search("ripgrep", "unstable").await.unwrap();
        assert!(
            packages.iter().any(|package| package.name == "ripgrep"),
            "results: {:?}",
            packages
                .iter()
                .map(|package| package.name.as_str())
                .collect::<Vec<_>>()
        );

        for channel in provider.channels() {
            provider
                .search("hello", &channel)
                .await
                .unwrap_or_else(|error| panic!("search on {channel} failed: {error:#}"));
        }
    }
}
