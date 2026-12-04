//! Downloading a release file, checking it against its signed checksum on the way.
use super::release::{Asset, agent, describe};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
};

/// How far a download has come, shared with the UI while it runs.
#[derive(Debug, Default)]
pub struct Progress {
    pub received: AtomicU64,
    pub total: AtomicU64,
    cancelled: AtomicBool,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return 0.;
        }
        (self.received.load(Ordering::Relaxed) as f32 / total as f32).clamp(0., 1.)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

pub const CANCELLED: &str = "The download was cancelled.";

/// Release files are well under this; anything bigger isn't one.
const LARGEST: u64 = 512 * 1024 * 1024;

pub fn hex(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Download `asset` into `out`, and fail unless it hashes to the signed checksum.
pub fn fetch(asset: &Asset, out: &mut impl Write, progress: &Progress) -> Result<(), String> {
    progress.received.store(0, Ordering::Relaxed);
    let mut response = agent()
        .get(&asset.url)
        .call()
        .map_err(|error| describe(&error))?;
    let length = response.body().content_length().unwrap_or(0);
    progress.total.store(length, Ordering::Relaxed);
    let mut body = response.body_mut().with_config().limit(LARGEST).reader();
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        if progress.cancelled() {
            return Err(CANCELLED.into());
        }
        let read = body
            .read(&mut buffer)
            .map_err(|error| format!("The download stopped: {error}."))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        out.write_all(&buffer[..read])
            .map_err(|error| format!("Couldn't save the download: {error}."))?;
        progress.received.fetch_add(read as u64, Ordering::Relaxed);
    }
    out.flush()
        .map_err(|error| format!("Couldn't save the download: {error}."))?;
    if hex(&hasher.finalize()) != asset.sha256 {
        return Err("The download doesn't match its signed checksum.".into());
    }
    Ok(())
}
