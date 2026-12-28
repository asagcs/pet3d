use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const LIMIT: u64 = 1024 * 1024;
const KEEP: usize = 2;

/// Appends to app.log and rotates it once it passes `limit`.
/// Known personal directories are replaced before anything reaches the file.
pub struct RotatingLog {
    path: PathBuf,
    file: Option<File>,
    size: u64,
    limit: u64,
    secrets: Vec<String>,
    line: Vec<u8>,
}

impl RotatingLog {
    pub fn open(path: &Path, limit: u64, secrets: &[String]) -> io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let size = file.metadata()?.len();
        let mut variants = Vec::new();
        for secret in secrets {
            if secret.len() < 4 {
                continue;
            }
            variants.push(secret.replace('\\', "\\\\"));
            variants.push(secret.clone());
            variants.push(secret.replace('\\', "/"));
        }
        variants.sort_by_key(|v| std::cmp::Reverse(v.len()));
        variants.dedup();
        let mut log = Self {
            path: path.to_path_buf(),
            file: Some(file),
            size,
            limit,
            secrets: variants,
            line: Vec::new(),
        };
        if log.size >= log.limit {
            log.rotate();
        }
        Ok(log)
    }

    fn older(&self, n: usize) -> PathBuf {
        self.path.with_extension(format!("log.{n}"))
    }

    fn rotate(&mut self) {
        self.file = None;
        let _ = fs::remove_file(self.older(KEEP));
        for n in (1..KEEP).rev() {
            let _ = fs::rename(self.older(n), self.older(n + 1));
        }
        if fs::rename(&self.path, self.older(1)).is_err() {
            // If rotation is impossible, truncate rather than grow without bound.
            let _ = File::create(&self.path);
        }
        self.file = OpenOptions::new().create(true).append(true).open(&self.path).ok();
        self.size = 0;
    }

    fn emit(&mut self) {
        if self.line.is_empty() {
            return;
        }
        let mut text = String::from_utf8_lossy(&self.line).into_owned();
        self.line.clear();
        for secret in &self.secrets {
            if text.contains(secret.as_str()) {
                text = text.replace(secret.as_str(), "<path>");
            }
        }
        if self.size + text.len() as u64 > self.limit && self.size > 0 {
            self.rotate();
        }
        if let Some(file) = self.file.as_mut() {
            if file.write_all(text.as_bytes()).is_ok() {
                self.size += text.len() as u64;
            }
        }
    }
}

impl Write for RotatingLog {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        for &b in buf {
            self.line.push(b);
            if b == b'\n' || self.line.len() > 8192 {
                self.emit();
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.emit();
        Ok(())
    }
}

pub fn init(paths: &crate::paths::AppPaths) {
    let mut secrets = vec![paths.data_dir.clone(), paths.exe_dir.clone()];
    if let Some(home) = dirs::home_dir() {
        secrets.push(home.to_string_lossy().into_owned());
    }
    let config = simplelog::ConfigBuilder::new()
        .set_time_format_rfc3339()
        .build();
    let term = simplelog::TermLogger::new(
        simplelog::LevelFilter::Info,
        config.clone(),
        simplelog::TerminalMode::Mixed,
        simplelog::ColorChoice::Auto,
    );
    let mut loggers: Vec<Box<dyn simplelog::SharedLogger>> = vec![term];
    if let Ok(file) = RotatingLog::open(&crate::paths::log_file(&paths.data_dir), LIMIT, &secrets) {
        loggers.push(simplelog::WriteLogger::new(simplelog::LevelFilter::Info, config, file));
    }
    let _ = simplelog::CombinedLogger::init(loggers);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_rotates_and_hides_personal_paths() {
        let dir = std::env::temp_dir().join(format!(
            "pet3d-log-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app.log");
        let home = r"C:\Users\someone".to_string();
        let mut log = RotatingLog::open(&path, 200, &[home.clone()]).unwrap();
        writeln!(log, "open {home}\\data and {:?}", home).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("someone"));
        assert!(text.contains("<path>"));
        for i in 0..100 {
            writeln!(log, "line number {i} with some padding").unwrap();
        }
        drop(log);
        let files: Vec<_> = fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(files.len(), 1 + KEEP);
        for file in files {
            assert!(file.metadata().unwrap().len() <= 200);
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
