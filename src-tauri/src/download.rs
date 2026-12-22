//! Downloads that survive a dropped connection.
//!
//! GameBanana's file servers are slow and sometimes cut a download off part
//! way. reqwest then fails with "error decoding response body", or the stream
//! just ends early. Instead of failing the install, we retry: when the server
//! supports byte ranges we resume from where it stopped, otherwise we start
//! over. Only after several tries in a row make no progress do we give up.

use anyhow::{Context, Result, anyhow, bail};
use futures_util::StreamExt;
use reqwest::{StatusCode, header};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

/// Give up after this many tries in a row that got no new bytes.
pub const MAX_STALLED_TRIES: u32 = 5;
/// Hard cap on tries, even if each one makes a little progress.
const MAX_TRIES: u32 = 25;

/// What the UI is told while a download runs.
pub struct Progress<'a> {
    pub file_name: &'a str,
    pub received: u64,
    pub total: u64,
    /// Set while waiting to retry, e.g. "Connection dropped. Resuming (try 2 of 5)…".
    pub note: Option<String>,
}

/// How one try ended when it didn't finish the file.
enum TryErr {
    /// Worth trying again (network error, cut off, 5xx).
    Retry(anyhow::Error),
    /// Trying again won't help (404, disk full, ...).
    Fatal(anyhow::Error),
}

struct Job<'a> {
    client: reqwest::Client,
    /// The URL we were given. GameBanana redirects it to a random mirror.
    origin: String,
    /// URL to fetch; after the first response, the final URL after redirects,
    /// so resumes go straight to the file server.
    url: String,
    dir: &'a Path,
    fallback_name: &'a (dyn Fn() -> String + Sync),
    file: Option<PathBuf>,
    file_name: String,
    received: u64,
    total: u64,
    /// ETag or Last-Modified of the file, sent as If-Range so a resume never
    /// glues two different versions of the file together.
    validator: Option<String>,
}

/// Download `url` into `dir` and return the saved file's path. The file name
/// comes from the server (Content-Disposition or URL), else `fallback_name`.
pub async fn fetch(url: &str, dir: &Path, fallback_name: &(dyn Fn() -> String + Sync), progress: &mut (dyn FnMut(Progress) + Send)) -> Result<PathBuf> {
    fetch_with(url, dir, fallback_name, progress, Duration::from_secs(1)).await
}

async fn fetch_with(url: &str, dir: &Path, fallback_name: &(dyn Fn() -> String + Sync), progress: &mut (dyn FnMut(Progress) + Send), backoff: Duration) -> Result<PathBuf> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("ZZZModManager/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(30))
        // A connection that sends nothing for this long is treated as dropped.
        .read_timeout(Duration::from_secs(60))
        .build()?;
    let mut job = Job { client, origin: url.to_string(), url: url.to_string(), dir, fallback_name, file: None, file_name: String::new(), received: 0, total: 0, validator: None };
    let mut stalled = 0;
    let mut tries = 0;
    loop {
        tries += 1;
        let before = job.received;
        let err = match job.try_once(progress).await {
            Ok(()) => return Ok(job.file.expect("file is set once a try succeeds")),
            Err(TryErr::Fatal(e)) => return Err(e),
            Err(TryErr::Retry(e)) => e,
        };
        stalled = if job.received > before { 1 } else { stalled + 1 };
        log::warn!("download try {tries} of {url} failed at {} of {} bytes: {err:#}", job.received, job.total);
        if stalled >= MAX_STALLED_TRIES || tries >= MAX_TRIES {
            let why = root_cause(&err);
            if job.received == 0 {
                bail!("Couldn't download the file (nothing arrived after {tries} tries). GameBanana may be busy; click Retry to try again. Last error: {why}");
            }
            let got = if job.total > 0 { format!("{} of {}", mb(job.received), mb(job.total)) } else { mb(job.received) };
            bail!("The download kept getting cut off ({got} after {tries} tries). GameBanana may be busy; click Retry to try again. Last error: {why}");
        }
        let what = if job.received > 0 { "Resuming" } else { "Retrying" };
        progress(Progress {
            file_name: &job.file_name,
            received: job.received,
            total: job.total,
            note: Some(format!("Connection dropped. {what} (try {} of {MAX_STALLED_TRIES})…", stalled + 1)),
        });
        // 1s, 2s, 4s, 8s ... between tries that make no progress.
        tokio::time::sleep(backoff * 2u32.pow(stalled.saturating_sub(1).min(4))).await;
    }
}

impl Job<'_> {
    async fn try_once(&mut self, progress: &mut (dyn FnMut(Progress) + Send)) -> Result<(), TryErr> {
        let resuming = self.file.is_some() && self.received > 0;
        let mut req = self.client.get(&self.url);
        if resuming {
            req = req.header(header::RANGE, format!("bytes={}-", self.received));
            if let Some(v) = &self.validator {
                req = req.header(header::IF_RANGE, v);
            }
        }
        let res = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                // Couldn't reach the mirror at all: let the next try pick another one.
                self.url = self.origin.clone();
                return Err(TryErr::Retry(e.into()));
            }
        };
        let status = res.status();
        if status == StatusCode::RANGE_NOT_SATISFIABLE && resuming && self.total > 0 && self.received >= self.total {
            return Ok(()); // we already had it all
        }
        if !status.is_success() {
            let e = anyhow!("server said {status}");
            let transient = status.is_server_error() || matches!(status, StatusCode::TOO_MANY_REQUESTS | StatusCode::REQUEST_TIMEOUT | StatusCode::RANGE_NOT_SATISFIABLE);
            if status == StatusCode::RANGE_NOT_SATISFIABLE {
                self.received = 0; // start over without a range
            }
            return Err(if transient { TryErr::Retry(e) } else { TryErr::Fatal(e.context("download failed")) });
        }

        // Did the server continue where we stopped, or send the whole file?
        let partial = status == StatusCode::PARTIAL_CONTENT;
        let append = resuming && partial && content_range_start(&res) == Some(self.received);
        if !append {
            self.received = 0;
            self.total = res.content_length().unwrap_or(0);
        } else if let Some(t) = content_range_total(&res) {
            self.total = t;
        }
        if self.file.is_none() {
            self.file_name = file_name_from(&res).unwrap_or_else(|| (self.fallback_name)());
            self.file = Some(self.dir.join(&self.file_name));
        }
        if !append {
            self.validator = validator_of(&res);
        }
        self.url = res.url().to_string();

        let path = self.file.clone().unwrap();
        let out = if append {
            tokio::fs::OpenOptions::new().append(true).open(&path).await
        } else {
            tokio::fs::File::create(&path).await
        };
        let mut out = out.with_context(|| format!("couldn't write {}", path.display())).map_err(TryErr::Fatal)?;

        progress(Progress { file_name: &self.file_name, received: self.received, total: self.total, note: None });
        let mut stream = res.bytes_stream();
        let mut last = std::time::Instant::now();
        let mut stream_err = None;
        while let Some(chunk) = stream.next().await {
            let chunk = match chunk {
                Ok(c) => c,
                Err(e) => {
                    stream_err = Some(e);
                    break;
                }
            };
            if let Err(e) = out.write_all(&chunk).await {
                return Err(TryErr::Fatal(anyhow::Error::from(e).context("couldn't save the download")));
            }
            self.received += chunk.len() as u64;
            if last.elapsed().as_millis() > 200 {
                progress(Progress { file_name: &self.file_name, received: self.received, total: self.total, note: None });
                last = std::time::Instant::now();
            }
        }
        // Flush before deciding anything: a tokio File dropped unflushed can
        // lose its last write, and the next try appends after it.
        out.flush().await.context("couldn't save the download").map_err(TryErr::Fatal)?;
        drop(out);
        progress(Progress { file_name: &self.file_name, received: self.received, total: self.total, note: None });
        if let Some(e) = stream_err {
            return Err(TryErr::Retry(e.into()));
        }
        if self.total > 0 && self.received < self.total {
            return Err(TryErr::Retry(anyhow!("connection closed early")));
        }
        Ok(())
    }
}

fn content_range(res: &reqwest::Response) -> Option<&str> {
    res.headers().get(header::CONTENT_RANGE)?.to_str().ok()?.strip_prefix("bytes ")
}

/// `Content-Range: bytes 100-999/1000` -> 100
fn content_range_start(res: &reqwest::Response) -> Option<u64> {
    content_range(res)?.split('-').next()?.trim().parse().ok()
}

/// `Content-Range: bytes 100-999/1000` -> 1000
fn content_range_total(res: &reqwest::Response) -> Option<u64> {
    content_range(res)?.rsplit('/').next()?.trim().parse().ok()
}

fn validator_of(res: &reqwest::Response) -> Option<String> {
    let h = res.headers();
    // A weak ETag can't be used with If-Range.
    h.get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .filter(|v| !v.starts_with("W/"))
        .or_else(|| h.get(header::LAST_MODIFIED).and_then(|v| v.to_str().ok()))
        .map(str::to_string)
}

/// Prefer the server's file name (it carries the real extension), else the URL's.
fn file_name_from(res: &reqwest::Response) -> Option<String> {
    let from_header = res
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split("filename=").nth(1))
        .map(|f| f.trim_matches(|c| c == '"' || c == ';' || c == ' ').to_string());
    let from_url = res.url().path_segments().and_then(|mut s| s.next_back().map(urlencoding_decode));
    from_header.or(from_url).filter(|s| !s.is_empty() && !s.contains(['/', '\\']) && s.contains('.'))
}

fn urlencoding_decode(s: &str) -> String {
    url::form_urlencoded::parse(format!("x={s}").as_bytes()).next().map(|(_, v)| v.to_string()).unwrap_or_else(|| s.to_string())
}

fn root_cause(e: &anyhow::Error) -> String {
    // reqwest's top-level message ("error decoding response body") hides the
    // useful part, so show the whole chain.
    let mut s = e.to_string();
    let mut src = std::error::Error::source(e.as_ref() as &dyn std::error::Error);
    while let Some(c) = src {
        let m = c.to_string();
        if !s.contains(&m) {
            s.push_str(": ");
            s.push_str(&m);
        }
        src = c.source();
    }
    s
}

fn mb(b: u64) -> String {
    format!("{:.1} MB", b as f64 / 1_048_576.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    /// How the fake server behaves on each request (by index; the last repeats).
    #[derive(Clone, Copy)]
    enum Plan {
        /// Honour Range, but send only this many bytes then hang up.
        CutAfter(usize),
        /// Ignore Range: always send the whole file from the start, cut after n.
        NoRangesCutAfter(usize),
        /// Send everything requested.
        Full,
        /// Reply with this status and no body.
        Status(u16),
    }

    struct Server {
        url: String,
        ranges: Arc<Mutex<Vec<Option<u64>>>>,
    }

    fn serve(body: Vec<u8>, plans: Vec<Plan>) -> Server {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/dl/mod.zip", l.local_addr().unwrap());
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let seen = ranges.clone();
        std::thread::spawn(move || {
            for (i, s) in l.incoming().enumerate() {
                let plan = plans[i.min(plans.len() - 1)];
                handle(s.unwrap(), &body, plan, &seen);
            }
        });
        Server { url, ranges }
    }

    fn handle(mut s: TcpStream, body: &[u8], plan: Plan, seen: &Mutex<Vec<Option<u64>>>) {
        let mut r = BufReader::new(s.try_clone().unwrap());
        let mut range = None;
        loop {
            let mut line = String::new();
            if r.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                break;
            }
            let lower = line.to_ascii_lowercase();
            if let Some(v) = lower.strip_prefix("range: bytes=") {
                range = v.trim().trim_end_matches('-').parse::<u64>().ok();
            }
        }
        seen.lock().unwrap().push(range);
        let n = body.len();
        let (head, data) = match plan {
            Plan::Status(code) => (format!("HTTP/1.1 {code} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"), &body[..0]),
            Plan::NoRangesCutAfter(_) => (format!("HTTP/1.1 200 OK\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n"), body),
            _ => match range {
                Some(start) => {
                    let st = start as usize;
                    (
                        format!("HTTP/1.1 206 Partial\r\nContent-Length: {}\r\nContent-Range: bytes {st}-{}/{n}\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n", n - st, n - 1),
                        &body[st..],
                    )
                }
                None => (format!("HTTP/1.1 200 OK\r\nContent-Length: {n}\r\nAccept-Ranges: bytes\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n"), body),
            },
        };
        let cut = match plan {
            Plan::CutAfter(k) | Plan::NoRangesCutAfter(k) => k.min(data.len()),
            _ => data.len(),
        };
        s.write_all(head.as_bytes()).ok();
        s.write_all(&data[..cut]).ok();
        s.flush().ok();
        // Drain so the close is a clean FIN, not a reset.
        s.shutdown(std::net::Shutdown::Write).ok();
        let _ = r.read(&mut [0u8; 64]);
    }

    fn body() -> Vec<u8> {
        (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect()
    }

    async fn run(srv: &Server) -> (Result<PathBuf>, Vec<String>, tempdir::Dir) {
        let dir = tempdir::Dir::new();
        let mut notes = Vec::new();
        let r = fetch_with(&srv.url, &dir.0, &|| "fallback.zip".into(), &mut |p| notes.extend(p.note), Duration::from_millis(1)).await;
        (r, notes, dir)
    }

    #[tokio::test]
    async fn resumes_a_cut_off_download() {
        let b = body();
        let srv = serve(b.clone(), vec![Plan::CutAfter(100_000), Plan::CutAfter(50_000), Plan::Full]);
        let (r, notes, _d) = run(&srv).await;
        let path = r.unwrap();
        assert_eq!(path.file_name().unwrap(), "mod.zip");
        assert_eq!(std::fs::read(&path).unwrap(), b);
        assert_eq!(*srv.ranges.lock().unwrap(), vec![None, Some(100_000), Some(150_000)]);
        assert_eq!(notes.len(), 2);
        assert!(notes[0].contains("Resuming"), "{notes:?}");
    }

    #[tokio::test]
    async fn starts_over_when_server_ignores_ranges() {
        let b = body();
        let srv = serve(b.clone(), vec![Plan::NoRangesCutAfter(120_000), Plan::Full]);
        let (r, _, _d) = run(&srv).await;
        assert_eq!(std::fs::read(r.unwrap()).unwrap(), b);
    }

    #[tokio::test]
    async fn retries_server_errors() {
        let b = body();
        let srv = serve(b.clone(), vec![Plan::Status(503), Plan::Full]);
        let (r, _, _d) = run(&srv).await;
        assert_eq!(std::fs::read(r.unwrap()).unwrap(), b);
    }

    #[tokio::test]
    async fn gives_a_clear_error_when_it_never_finishes() {
        let srv = serve(body(), vec![Plan::NoRangesCutAfter(10_000)]);
        let (r, _, _d) = run(&srv).await;
        let e = r.unwrap_err().to_string();
        assert!(e.contains("kept getting cut off") && e.contains("5 tries"), "{e}");
        assert_eq!(srv.ranges.lock().unwrap().len(), MAX_STALLED_TRIES as usize);
    }

    #[tokio::test]
    async fn says_when_nothing_arrived() {
        let srv = serve(body(), vec![Plan::Status(503)]);
        let (r, _, _d) = run(&srv).await;
        let e = r.unwrap_err().to_string();
        assert!(e.contains("nothing arrived after 5 tries") && e.contains("503"), "{e}");
    }

    #[tokio::test]
    async fn does_not_retry_not_found() {
        let srv = serve(body(), vec![Plan::Status(404)]);
        let (r, _, _d) = run(&srv).await;
        assert!(r.unwrap_err().to_string().contains("download failed"));
        assert_eq!(srv.ranges.lock().unwrap().len(), 1);
    }

    mod tempdir {
        pub struct Dir(pub std::path::PathBuf);
        impl Dir {
            pub fn new() -> Self {
                let p = std::env::temp_dir().join(format!("zzz-dl-test-{}", uuid::Uuid::new_v4()));
                std::fs::create_dir_all(&p).unwrap();
                Dir(p)
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                std::fs::remove_dir_all(&self.0).ok();
            }
        }
    }
}
