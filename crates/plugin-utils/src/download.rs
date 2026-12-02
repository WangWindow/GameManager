//! Network fetching and downloads with size limits and progress reporting.

use std::fs::OpenOptions;
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use ureq::Agent;

use gamemanager_core::{OperationProgress, invalid};

const CHUNK: usize = 64 * 1024;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

pub fn fetch(url: &str, limit: u64) -> io::Result<Vec<u8>> {
    let agent = agent();
    let mut response = agent.get(url).call().map_err(io::Error::other)?;
    let mut data = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(limit + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err(invalid("download exceeds its size limit"));
    }
    Ok(data)
}

/// Streams a download while reporting actual transferred bytes.
///
/// `total` is `None` when the response has no trustworthy `Content-Length`.
/// Progress is emitted immediately, at most about once per 100 ms while chunks
/// arrive, and once more after the last byte.
pub fn download_with_progress(
    url: &str,
    path: &Path,
    limit: u64,
    artifact: &'static str,
    progress: &mut dyn FnMut(OperationProgress),
) -> io::Result<()> {
    let agent = agent();
    let mut response = agent.get(url).call().map_err(io::Error::other)?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    let mut output = OpenOptions::new().create_new(true).write(true).open(path)?;
    transfer(
        &mut response.body_mut().as_reader().take(limit + 1),
        &mut output,
        limit,
        total,
        artifact,
        progress,
    )?;
    output.sync_all()
}

fn agent() -> Agent {
    Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .into()
}

pub fn transfer(
    reader: &mut dyn Read,
    writer: &mut dyn Write,
    limit: u64,
    total: Option<u64>,
    artifact: &'static str,
    progress: &mut dyn FnMut(OperationProgress),
) -> io::Result<()> {
    let report = |downloaded: u64, progress: &mut dyn FnMut(OperationProgress)| {
        progress(OperationProgress::Downloading {
            artifact,
            downloaded,
            total,
        });
    };
    report(0, progress);
    let mut downloaded = 0_u64;
    let mut buffer = vec![0_u8; CHUNK];
    let mut last = Instant::now();
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        downloaded = downloaded
            .checked_add(count as u64)
            .ok_or_else(|| invalid("download exceeds its size limit"))?;
        if downloaded > limit {
            return Err(invalid("download exceeds its size limit"));
        }
        writer.write_all(&buffer[..count])?;
        if last.elapsed() >= PROGRESS_INTERVAL {
            report(downloaded, progress);
            last = Instant::now();
        }
    }
    report(downloaded, progress);
    Ok(())
}
