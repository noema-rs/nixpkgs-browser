pub mod nixpkgs;

use anyhow::Result;
use async_trait::async_trait;

#[derive(Debug, Clone, Default)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub description: String,
    pub long_description: String,
    pub homepage: String,
    pub license: String,
    pub programs: Vec<String>,
}

#[async_trait]
pub trait SearchProvider: Send + Sync {
    async fn search(&self, query: &str, channel: &str) -> Result<Vec<Package>>;
}
