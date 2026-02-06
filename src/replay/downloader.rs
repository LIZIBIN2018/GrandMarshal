//! Replay downloader for generals.io
//!
//! Downloads replay files from the S3 bucket.

use reqwest::Client;
use thiserror::Error;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use tracing::{debug, info, warn};

/// Errors during replay download
#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("HTTP request failed: {0}")]
    HttpError(#[from] reqwest::Error),
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
    #[error("Replay not found: {0}")]
    NotFound(String),
    #[error("Invalid replay ID: {0}")]
    InvalidId(String),
}

/// S3 bucket URL for replays
const REPLAY_BASE_URL: &str = "https://generalsio-replays-na.s3.amazonaws.com";

/// Alternative URL (EU bucket)
const REPLAY_BASE_URL_EU: &str = "https://generalsio-replays-eu.s3.amazonaws.com";

/// Replay downloader
pub struct ReplayDownloader {
    client: Client,
    output_dir: String,
}

impl ReplayDownloader {
    /// Create a new downloader
    pub fn new(output_dir: impl Into<String>) -> Self {
        Self {
            client: Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .expect("Failed to create HTTP client"),
            output_dir: output_dir.into(),
        }
    }

    /// Download a replay by ID
    pub async fn download(&self, replay_id: &str) -> Result<Vec<u8>, DownloadError> {
        // Validate replay ID format
        if replay_id.is_empty() || replay_id.len() < 10 {
            return Err(DownloadError::InvalidId(replay_id.to_string()));
        }

        // Try NA bucket first
        let url = format!("{}/{}.gior", REPLAY_BASE_URL, replay_id);
        debug!("Downloading replay from: {}", url);

        let response = self.client.get(&url).send().await?;

        if response.status() == reqwest::StatusCode::NOT_FOUND {
            // Try EU bucket
            let url_eu = format!("{}/{}.gior", REPLAY_BASE_URL_EU, replay_id);
            debug!("Trying EU bucket: {}", url_eu);
            
            let response_eu = self.client.get(&url_eu).send().await?;
            
            if response_eu.status() == reqwest::StatusCode::NOT_FOUND {
                return Err(DownloadError::NotFound(replay_id.to_string()));
            }
            
            let bytes = response_eu.bytes().await?;
            return Ok(bytes.to_vec());
        }

        let bytes = response.bytes().await?;
        Ok(bytes.to_vec())
    }

    /// Download and save a replay to file
    pub async fn download_to_file(&self, replay_id: &str) -> Result<String, DownloadError> {
        let data = self.download(replay_id).await?;
        
        // Ensure output directory exists
        fs::create_dir_all(&self.output_dir).await?;
        
        let file_path = format!("{}/{}.gior", self.output_dir, replay_id);
        let mut file = fs::File::create(&file_path).await?;
        file.write_all(&data).await?;
        
        info!("Saved replay to: {}", file_path);
        Ok(file_path)
    }

    /// Download multiple replays in parallel
    pub async fn download_many(&self, replay_ids: &[String]) -> Vec<Result<String, DownloadError>> {
        use futures::future::join_all;
        
        let futures: Vec<_> = replay_ids
            .iter()
            .map(|id| self.download_to_file(id))
            .collect();
        
        join_all(futures).await
    }

    /// List downloaded replays in output directory
    pub async fn list_downloaded(&self) -> Result<Vec<String>, DownloadError> {
        let mut entries = fs::read_dir(&self.output_dir).await?;
        let mut replay_ids = Vec::new();

        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if let Some(ext) = path.extension() {
                if ext == "gior" {
                    if let Some(stem) = path.file_stem() {
                        replay_ids.push(stem.to_string_lossy().to_string());
                    }
                }
            }
        }

        Ok(replay_ids)
    }
}

/// Fetch recent replays from the leaderboard API (if available)
#[allow(dead_code)]
pub async fn fetch_recent_replays(_count: usize) -> Result<Vec<String>, DownloadError> {
    // Note: generals.io doesn't have a public API for listing replays
    // This would need to be implemented by scraping or using an unofficial API
    warn!("fetch_recent_replays not implemented - generals.io has no public replay list API");
    Ok(Vec::new())
}

/// Fetch replays for a specific user
#[allow(dead_code)]
pub async fn fetch_user_replays(_username: &str, _count: usize) -> Result<Vec<String>, DownloadError> {
    // Note: Would need to use the generals.io profile page or an API
    warn!("fetch_user_replays not implemented - would need web scraping");
    Ok(Vec::new())
}
