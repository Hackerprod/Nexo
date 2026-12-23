//! The outside world of a running program: console, arguments and files.
use std::fs;
use std::io::{self, BufRead, BufReader, BufWriter, IsTerminal, Read, Write};
use std::path::Path;

use super::error;

pub struct Host {
    input: Box<dyn BufRead>,
    output: Box<dyn Write>,
    errors: Box<dyn Write>,
    /// A person is watching: show each write at once.
    interactive: bool,
    at_start: bool,
    args: Vec<String>,
    /// Last failed file operation, to name the path if `Main` returns it.
    last: Option<(i64, String)>,
}

impl Host {
    /// Console of this process.
    pub fn system(args: Vec<String>) -> Self {
        Self {
            input: Box::new(BufReader::new(io::stdin())),
            output: Box::new(BufWriter::with_capacity(1 << 16, io::stdout())),
            errors: Box::new(io::stderr()),
            interactive: io::stdout().is_terminal(),
            at_start: true,
            args,
            last: None,
        }
    }

    pub fn with_streams(
        input: Box<dyn BufRead>,
        output: Box<dyn Write>,
        errors: Box<dyn Write>,
        args: Vec<String>,
    ) -> Self {
        Self {
            input,
            output,
            errors,
            interactive: false,
            at_start: true,
            args,
            last: None,
        }
    }

    pub fn args(&self) -> &[String] {
        &self.args
    }
    pub fn arg(&self, index: i64) -> Option<String> {
        self.args.get(usize::try_from(index).ok()?).cloned()
    }

    pub fn print(&mut self, text: &str, line: bool) -> Result<(), i64> {
        let mut write = || {
            self.output.write_all(text.as_bytes())?;
            if line {
                self.output.write_all(b"\n")?;
            }
            if self.interactive {
                self.output.flush()?;
            }
            io::Result::Ok(())
        };
        write().map_err(|_| error::CONSOLE_WRITE)
    }

    pub fn print_error(&mut self, text: &str) -> Result<(), i64> {
        self.output
            .flush()
            .and_then(|()| self.errors.write_all(format!("{text}\n").as_bytes()))
            .map_err(|_| error::CONSOLE_WRITE)
    }

    pub fn read_line(&mut self) -> Result<Option<String>, i64> {
        self.output.flush().map_err(|_| error::CONSOLE_WRITE)?;
        let mut line = Vec::new();
        let count = self
            .input
            .read_until(b'\n', &mut line)
            .map_err(|_| error::CONSOLE_READ)?;
        if count == 0 {
            return Ok(None);
        }
        if line.last() == Some(&b'\n') {
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
        }
        if std::mem::take(&mut self.at_start) {
            strip_mark(&mut line);
        }
        String::from_utf8(line)
            .map(Some)
            .map_err(|_| error::NOT_UTF8)
    }

    /// Shows pending output; `false` if it could not be written.
    pub fn flush(&mut self) -> bool {
        self.output.flush().is_ok()
    }

    /// Line for standard error when `Main` returns `Err(code)`.
    pub fn report(&self, code: i64) -> String {
        error::report(code, self.last.as_ref())
    }

    fn named<T>(&mut self, path: &str, result: Result<T, i64>) -> Result<T, i64> {
        if let Err(code) = &result {
            self.last = Some((*code, path.to_owned()));
        }
        result
    }

    pub fn read_text(&mut self, path: &str) -> Result<String, i64> {
        let read = || {
            check_file(path)?;
            let mut bytes = Vec::new();
            fs::File::open(path)
                .and_then(|mut file| file.read_to_end(&mut bytes))
                .map_err(|e| code(&e))?;
            strip_mark(&mut bytes);
            String::from_utf8(bytes).map_err(|_| error::NOT_UTF8)
        };
        let result = read();
        self.named(path, result)
    }

    pub fn write_text(&mut self, path: &str, text: &str, append: bool) -> Result<(), i64> {
        let write = || {
            check_file(path)?;
            fs::OpenOptions::new()
                .create(true)
                .write(!append)
                .truncate(!append)
                .append(append)
                .open(path)
                .and_then(|mut file| file.write_all(text.as_bytes()))
                .map_err(|e| code(&e))
        };
        let result = write();
        self.named(path, result)
    }

    pub fn size(&mut self, path: &str) -> Result<i64, i64> {
        let result = check_file(path)
            .and_then(|()| fs::metadata(path).map_err(|e| code(&e)))
            .map(|data| data.len() as i64);
        self.named(path, result)
    }

    pub fn list_dir(&mut self, path: &str) -> Result<Vec<String>, i64> {
        let list = || {
            check_path(path)?;
            if !is_dir(path) && exists(path) {
                return Err(error::NOT_DIR);
            }
            let mut names = Vec::new();
            for entry in fs::read_dir(path).map_err(|e| code(&e))? {
                let name = entry.map_err(|e| code(&e))?.file_name();
                names.push(name.into_string().map_err(|_| error::NOT_UTF8)?);
            }
            names.sort_unstable();
            Ok(names)
        };
        let result = list();
        self.named(path, result)
    }

    /// Creates the missing parents too. An existing directory is fine.
    pub fn create_dir(&mut self, path: &str) -> Result<(), i64> {
        let result = check_path(path).and_then(|()| {
            if !is_dir(path) && exists(path) {
                return Err(error::EXISTS);
            }
            fs::create_dir_all(path).map_err(|e| code(&e))
        });
        self.named(path, result)
    }

    pub fn delete(&mut self, path: &str) -> Result<(), i64> {
        let result = check_file(path).and_then(|()| fs::remove_file(path).map_err(|e| code(&e)));
        self.named(path, result)
    }

    /// Only an empty directory.
    pub fn delete_dir(&mut self, path: &str) -> Result<(), i64> {
        let result = check_path(path).and_then(|()| {
            if !is_dir(path) && exists(path) {
                return Err(error::NOT_DIR);
            }
            fs::remove_dir(path).map_err(|e| code(&e))
        });
        self.named(path, result)
    }

    /// Never replaces an existing destination.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), i64> {
        if let Err(code) = check_path(to) {
            return self.named(to, Err(code));
        }
        if exists(from) && exists(to) {
            return self.named(to, Err(error::EXISTS));
        }
        let result = check_path(from).and_then(|()| fs::rename(from, to).map_err(|e| code(&e)));
        self.named(from, result)
    }
}

pub fn exists(path: &str) -> bool {
    check_path(path).is_ok() && Path::new(path).exists()
}
pub fn is_dir(path: &str) -> bool {
    check_path(path).is_ok() && Path::new(path).is_dir()
}

fn check_path(path: &str) -> Result<(), i64> {
    if path.is_empty() || path.contains('\0') {
        return Err(error::BAD_PATH);
    }
    Ok(())
}
fn check_file(path: &str) -> Result<(), i64> {
    check_path(path)?;
    if is_dir(path) {
        return Err(error::IS_DIR);
    }
    Ok(())
}

fn strip_mark(bytes: &mut Vec<u8>) {
    if bytes.starts_with(b"\xEF\xBB\xBF") {
        bytes.drain(..3);
    }
}

#[cfg(windows)]
fn code(failure: &io::Error) -> i64 {
    match failure.raw_os_error() {
        Some(2 | 3 | 53 | 67) => error::NOT_FOUND,
        Some(5 | 19) => error::DENIED,
        Some(32 | 33) => error::IN_USE,
        Some(39 | 112) => error::DISK_FULL,
        Some(80 | 183) => error::EXISTS,
        Some(123 | 161 | 206) => error::BAD_PATH,
        Some(145) => error::NOT_EMPTY,
        Some(267) => error::NOT_DIR,
        _ => error::OTHER_FILE,
    }
}

#[cfg(not(windows))]
fn code(failure: &io::Error) -> i64 {
    use io::ErrorKind as E;
    match failure.kind() {
        // A path through a file names nothing, as Windows reports it.
        E::NotFound | E::NotADirectory => error::NOT_FOUND,
        E::PermissionDenied | E::ReadOnlyFilesystem => error::DENIED,
        E::AlreadyExists => error::EXISTS,
        E::IsADirectory => error::IS_DIR,
        E::InvalidFilename => error::BAD_PATH,
        E::StorageFull | E::QuotaExceeded => error::DISK_FULL,
        E::DirectoryNotEmpty => error::NOT_EMPTY,
        E::ResourceBusy | E::ExecutableFileBusy => error::IN_USE,
        _ => error::OTHER_FILE,
    }
}
