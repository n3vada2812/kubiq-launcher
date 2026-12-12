//! Downloading files safely and fast.
//!
//! - Files that already exist with the right size are skipped (second launch is instant).
//! - Every download is checked against Mojang's SHA-1, so a broken file is never used.
//! - Files are written to `*.part` first and renamed at the end, so a cancelled
//!   download never leaves a half-written file behind.
//! - Up to `PARALLEL` downloads run at once (a version has ~4000 small sound/texture files).

use futures::{StreamExt, stream};
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

const PARALLEL: usize = 16;
const RETRIES: u32 = 3;

/// One file to download.
#[derive(Clone, Debug)]
pub struct Job {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

/// One shared HTTP client for the whole app (reuses connections).
pub fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            // Services like Modrinth ask launchers to identify themselves.
            .user_agent(concat!("Kubiq/", env!("CARGO_PKG_VERSION")))
            // Without these, a dropped connection would leave "Wird vorbereitet …" hanging forever.
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(30))
            .build()
            .expect("could not build HTTP client")
    })
}

/// Turns a network error into a sentence a player understands.
pub fn net_error(e: &reqwest::Error) -> String {
    let host = e.url().and_then(|u| u.host_str()).unwrap_or("dem Server").to_string();
    if e.is_timeout() {
        tr!("{host} antwortet nicht (Zeitüberschreitung). Ist dein Internet langsam oder weg?", "{host} doesn't answer (timeout). Is your internet slow or down?")
    } else if e.is_connect() || e.is_request() {
        tr!("Keine Verbindung zu {host}. Bist du online?", "No connection to {host}. Are you online?")
    } else if let Some(status) = e.status() {
        match status.as_u16() {
            404 => tr!("{host} kennt diese Datei nicht (404).", "{host} doesn't know this file (404)."),
            429 => tr!("{host} bekommt gerade zu viele Anfragen. Versuch es gleich nochmal.", "{host} is getting too many requests right now. Try again in a moment."),
            code if code >= 500 => tr!("{host} hat gerade ein Problem (Fehler {code}). Versuch es später nochmal.", "{host} has a problem right now (error {code}). Try again later."),
            code => tr!("{host} lehnt die Anfrage ab (Fehler {code}).", "{host} refuses the request (error {code})."),
        }
    } else if e.is_decode() {
        if host == "dem Server" { tr!("Der Server hat eine unerwartete Antwort geschickt.", "The server sent an unexpected answer.") } else { tr!("{host} hat eine unerwartete Antwort geschickt.", "{host} sent an unexpected answer.") }
    } else {
        tr!("Problem beim Laden von {host}: {e}", "Problem downloading from {host}: {e}")
    }
}

/// Downloads JSON and parses it into `T`.
pub async fn get_json<T: serde::de::DeserializeOwned>(url: &str) -> Result<T, String> {
    client()
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| net_error(&e))?
        .json()
        .await
        .map_err(|e| net_error(&e))
}

/// Sends JSON with POST and parses the JSON answer (Modrinth's "look up many files at once").
pub async fn post_json<T: serde::de::DeserializeOwned>(url: &str, body: &serde_json::Value) -> Result<T, String> {
    client()
        .post(url)
        .json(body)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| net_error(&e))?
        .json()
        .await
        .map_err(|e| net_error(&e))
}

pub fn sha1_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// True if the file is missing or has the wrong size.
fn needs_download(job: &Job) -> bool {
    match std::fs::metadata(&job.path) {
        Err(_) => true,
        Ok(meta) => job.size.is_some_and(|s| s != meta.len()),
    }
}

async fn fetch_once(job: &Job) -> Result<(), String> {
    let bytes = client()
        .get(&job.url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| net_error(&e))?
        .bytes()
        .await
        .map_err(|e| net_error(&e))?;

    if let Some(expected) = &job.sha1 {
        let actual = sha1_hex(&bytes);
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(tr!("Prüfsumme falsch (erwartet {expected}, bekommen {actual})", "Wrong checksum (expected {expected}, got {actual})"));
        }
    }

    if let Some(parent) = job.path.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|e| e.to_string())?;
    }
    // Unique temp name, so two instances downloading the same file at once don't collide.
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut tmp_name = job.path.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(format!(".{n}.part"));
    let tmp = job.path.with_file_name(tmp_name);
    tokio::fs::write(&tmp, &bytes).await.map_err(|e| e.to_string())?;
    tokio::fs::rename(&tmp, &job.path).await.map_err(|e| e.to_string())
}

/// Downloads one file, retrying a few times on network hiccups.
pub async fn fetch(job: &Job) -> Result<(), String> {
    let mut last_err = String::new();
    for _ in 0..RETRIES {
        match fetch_once(job).await {
            Ok(()) => return Ok(()),
            Err(e) => last_err = e,
        }
    }
    let name = job.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Err(tr!("Konnte {name} nicht laden: {last_err}", "Could not download {name}: {last_err}"))
}

/// Downloads all jobs that are not already on disk, `PARALLEL` at a time.
/// `on_progress(done, total)` is called as files finish.
pub async fn fetch_all(jobs: Vec<Job>, on_progress: impl Fn(u64, u64)) -> Result<(), String> {
    let todo: Vec<Job> = jobs.into_iter().filter(needs_download).collect();
    let total = todo.len() as u64;
    on_progress(0, total);
    if total == 0 {
        return Ok(());
    }

    let mut results = stream::iter(todo.iter().map(fetch)).buffer_unordered(PARALLEL);
    let mut done = 0;
    while let Some(result) = results.next().await {
        result?; // stop at the first file that fails even after retries
        done += 1;
        // Don't flood the UI: report every 20 files and at the end.
        if done % 20 == 0 || done == total {
            on_progress(done, total);
        }
    }
    Ok(())
}

/// Reads a file from disk if it's there and matches `sha1`, otherwise downloads it first.
/// Used for small JSON files we need to parse (version info, asset index).
pub async fn cached_bytes(url: &str, path: &Path, sha1: Option<&str>) -> Result<Vec<u8>, String> {
    if let Ok(bytes) = tokio::fs::read(path).await {
        if sha1.is_none_or(|s| sha1_hex(&bytes).eq_ignore_ascii_case(s)) {
            return Ok(bytes);
        }
    }
    fetch(&Job { url: url.into(), path: path.into(), sha1: sha1.map(Into::into), size: None }).await?;
    tokio::fs::read(path).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn sha1_of_known_text() {
        assert_eq!(super::sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }
}
