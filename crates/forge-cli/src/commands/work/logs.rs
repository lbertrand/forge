use std::io::{BufRead, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::Instant;

#[allow(dead_code)]
pub struct LogStreamer {
    path: PathBuf,
    id: String,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
}

#[allow(dead_code)]
impl LogStreamer {
    pub fn new(path: PathBuf, id: String, tx: tokio::sync::mpsc::UnboundedSender<String>) -> Self {
        Self { path, id, tx }
    }

    pub async fn stream(self, timeout: Duration) -> anyhow::Result<()> {
        let start = Instant::now();
        let mut pos = 0;

        while start.elapsed() < timeout {
            if self.path.exists() {
                let mut file = std::fs::File::open(&self.path)?;
                file.seek(SeekFrom::Start(pos))?;
                let reader = std::io::BufReader::new(file);

                for line in reader.lines() {
                    let line = line?;
                    let _ = self.tx.send(format!("[{}] {}", self.id, line));
                    pos += (line.len() + 1) as u64;
                }
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        Ok(())
    }
}
