//! A copy of the database, made before anything is done to it that cannot be undone.
//!
//! It is a file that `mariadb-dump` writes, packed, beside one with its sum and one that says what it is of. The hotel does
//! not go on without it, unless it is told to do without copies. The oldest are thrown away when there are too many.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use flate2::Compression;
use flate2::write::GzEncoder;
use polaris_persistence::{DatabaseConfig, Version};
use serde_json::json;
use sha2::{Digest, Sha256};

/// How often it is looked whether the copy is made.
const GLANCE: Duration = Duration::from_millis(50);

/// How much is kept of what the program that makes it complains of.
const COMPLAINT: usize = 16 * 1024;

/// What the names of all copies begin and end with.
const BEGINS: &str = "polaris-";
const ENDS: &str = ".sql.gz";

/// How copies are made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    /// The folder they are put in.
    pub folder: PathBuf,
    /// How many are kept.
    pub keep: usize,
    /// How long one may take.
    pub patience: Duration,
    /// The program that makes them.
    pub program: String,
}

/// As they are made unless a hotel has it otherwise.
impl Default for Backup {
    fn default() -> Self {
        Self {
            folder: PathBuf::from("backups/database"),
            keep: 7,
            patience: Duration::from_secs(900),
            program: "mariadb-dump".to_owned(),
        }
    }
}

/// Why there is no copy.
#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    /// The program that makes it is not there.
    #[error("the database is not copied, as {program} cannot be started: {error}")]
    Program {
        /// Which that is.
        program: String,
        /// Why not.
        error: io::Error,
    },
    /// It gave up.
    #[error("the database is not copied: {0}")]
    Failed(String),
    /// It took too long.
    #[error("the database is not copied within {} seconds", .0.as_secs())]
    Late(Duration),
    /// The file cannot be written.
    #[error("the copy of the database cannot be written: {0}")]
    File(#[from] io::Error),
}

/// A file that is thrown away unless it is wanted after all.
#[derive(Debug)]
struct Draft(PathBuf);

impl Draft {
    /// Gives it the name it is to have.
    fn publish(self, name: &Path) -> io::Result<Self> {
        fs::rename(&self.0, name)?;
        Ok(Self(name.to_owned()))
    }

    fn keep(mut self) {
        self.0 = PathBuf::new();
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            // It may never have been made.
            let _ = fs::remove_file(&self.0);
        }
    }
}

impl Backup {
    /// Makes one before these migrations are run, of which the first and the last are named.
    pub(super) fn make(
        &self,
        access: &DatabaseConfig,
        (first, last): (Version, Version),
        pending: &[String],
    ) -> Result<(), BackupError> {
        fs::create_dir_all(&self.folder)?;
        let now = jiff::Timestamp::now();
        let moment = now.strftime("%Y%m%dT%H%M%S%3fZ");
        let base = format!(
            "{BEGINS}{}-{moment}-before-v{first}-v{last}",
            tame(&access.database)
        );
        let name = |more: &str| self.folder.join(format!("{base}{ENDS}{more}"));
        let ended = |file: &Path| {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            Draft(self.folder.join(format!("{name}.part")))
        };

        tracing::info!(folder = %self.folder.display(), "the database is copied before anything is done to it");
        let archive = name("");
        let draft = ended(&archive);
        let size = self.dump(access, &draft.0, &base)?;
        let sum = sum(&draft.0)?;
        let packed = fs::metadata(&draft.0)?.len();
        let archive_name = format!("{base}{ENDS}");
        let whole = draft.publish(&archive)?;

        let sums = name(".sha256");
        let draft = ended(&sums);
        create(&draft.0)?.write_all(format!("{sum}  {archive_name}\n").as_bytes())?;
        let sums = draft.publish(&sums)?;

        let about = json!({
            "formatVersion": 1,
            "createdAt": now.to_string(),
            "database": access.database,
            "pendingVersions": pending,
            "archive": archive_name,
            "compressedBytes": packed,
            "uncompressedBytes": size,
            "sha256": sum,
            "tool": self.program,
        });
        let manifest = name(".json");
        let draft = ended(&manifest);
        create(&draft.0)?.write_all(format!("{about}\n").as_bytes())?;
        let manifest = draft.publish(&manifest)?;

        self.throw_old_away()?;
        for file in [whole, sums, manifest] {
            file.keep();
        }
        tracing::info!(file = %archive.display(), bytes = packed, "the database is copied");
        Ok(())
    }

    /// Has the program write everything there is into a file, and says how much that was before it was packed.
    fn dump(&self, access: &DatabaseConfig, file: &Path, base: &str) -> Result<u64, BackupError> {
        // Anybody can see what a program is started with, so it reads the password out of a file.
        let secrets = Draft(self.folder.join(format!(".{base}.cnf")));
        create(&secrets.0)?.write_all(options(access).as_bytes())?;
        let mut named = std::ffi::OsString::from("--defaults-extra-file=");
        named.push(&secrets.0);
        let mut child = Command::new(&self.program)
            .arg(named)
            .args([
                "--single-transaction",
                "--quick",
                "--routines",
                "--events",
                "--triggers",
                "--hex-blob",
                "--default-character-set=utf8mb4",
                "--add-drop-database",
                "--databases",
                &access.database,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| BackupError::Program {
                program: self.program.clone(),
                error,
            })?;

        let (told, complaint) = (child.stdout.take(), child.stderr.take());
        let packed = GzEncoder::new(create(file)?, Compression::default());
        let packing = thread::spawn(move || pack(told, packed));
        let complaining = thread::spawn(move || complaints(complaint));
        let ended = self.wait(&mut child);
        // Both end with the program.
        let size = packing.join();
        let complaint = complaining.join().unwrap_or_default();
        if !ended? {
            return Err(BackupError::Failed(if complaint.is_empty() {
                format!("{} gave up", self.program)
            } else {
                complaint
            }));
        }
        match size {
            Ok(Ok(0)) | Err(_) => Err(BackupError::Failed("there is nothing in it".to_owned())),
            Ok(Ok(size)) => Ok(size),
            Ok(Err(error)) => Err(error.into()),
        }
    }

    /// Whether it did what it should, once it has ended.
    fn wait(&self, child: &mut Child) -> Result<bool, BackupError> {
        let began = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status.success()),
                Ok(None) if began.elapsed() < self.patience => thread::sleep(GLANCE),
                other => {
                    // It may have ended just now.
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(other
                        .err()
                        .map_or(BackupError::Late(self.patience), BackupError::File));
                }
            }
        }
    }

    fn throw_old_away(&self) -> io::Result<()> {
        let mut copies: Vec<(SystemTime, PathBuf)> = Vec::new();
        for file in fs::read_dir(&self.folder)? {
            let file = file?;
            let name = file.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(BEGINS) && name.ends_with(ENDS) && file.file_type()?.is_file() {
                copies.push((file.metadata()?.modified()?, file.path()));
            }
        }
        copies.sort();
        copies.reverse();
        for (_, copy) in copies.into_iter().skip(self.keep.max(1)) {
            fs::remove_file(&copy)?;
            for more in [".sha256", ".json"] {
                let mut beside = copy.clone().into_os_string();
                beside.push(more);
                // Somebody may have done that already.
                let _ = fs::remove_file(beside);
            }
        }
        Ok(())
    }
}

/// Makes a file that nobody else may read, as there are passwords in it, or what stands for them. Windows goes by the folder.
fn create(file: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file)
}

/// What a name may have in it that is part of that of a file.
fn tame(name: &str) -> String {
    let tame = |sign: char| {
        let is_tame = sign.is_ascii_alphanumeric() || matches!(sign, '.' | '_' | '-');
        if is_tame { sign } else { '_' }
    };
    name.chars().map(tame).collect()
}

/// Where the database is, as the program reads it.
fn options(access: &DatabaseConfig) -> String {
    let quoted = |text: &str| {
        // A line that ends would begin another.
        let text = text.replace(['\r', '\n', '\0'], "");
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    };
    format!(
        "[client]\nprotocol=tcp\nhost={}\nport={}\nuser={}\npassword={}\n",
        quoted(&access.host),
        access.port,
        quoted(&access.user),
        quoted(&access.password)
    )
}

fn pack(source: Option<impl Read>, mut target: GzEncoder<File>) -> io::Result<u64> {
    let mut size = 0;
    if let Some(mut source) = source {
        size = io::copy(&mut source, &mut target)?;
    }
    target.finish()?.sync_all()?;
    Ok(size)
}

/// The beginning of what it complains of. The rest is read too, or it would wait for that for ever.
fn complaints(source: Option<impl Read>) -> String {
    let mut all = Vec::new();
    if let Some(mut source) = source {
        let mut part = [0; 4096];
        while let Ok(count @ 1..) = source.read(&mut part) {
            let left = COMPLAINT.saturating_sub(all.len());
            all.extend(part.iter().take(count.min(left)));
        }
    }
    String::from_utf8_lossy(&all).trim().to_owned()
}

fn sum(file: &Path) -> io::Result<String> {
    let mut sum = Sha256::new();
    io::copy(&mut File::open(file)?, &mut sum)?;
    Ok(format!("{:x}", sum.finalize()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_password_cannot_say_anything_else_to_the_program() {
        let access = DatabaseConfig {
            password: "a\"b\\c\nhost=evil".to_owned(),
            ..DatabaseConfig::default()
        };
        let text = options(&access);
        assert!(
            text.ends_with("password=\"a\\\"b\\\\chost=evil\"\n"),
            "{text}"
        );
        assert_eq!(tame("my hotel/../é"), "my_hotel_..__");
    }
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod with_a_program {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// A folder that is gone after the test, with a program in it that stands in for the real one.
    struct Desk(PathBuf);

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    impl Desk {
        fn new(name: &str) -> Self {
            let own = format!("polaris-backup-{}-{name}", std::process::id());
            let folder = std::env::temp_dir().join(own);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn backup(&self, program: &str) -> Backup {
            // Through the shell that is there anyway, so that nothing is run that is still being written.
            let file = self.0.join("dump");
            fs::write(&file, format!("#!/bin/sh\n{program}\n")).unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
            Backup {
                folder: self.0.join("copies"),
                keep: 2,
                patience: Duration::from_secs(20),
                program: file.to_string_lossy().into_owned(),
            }
        }

        fn copies(&self) -> Vec<String> {
            let files = fs::read_dir(self.0.join("copies")).unwrap();
            let files = files.map(|it| it.unwrap().file_name().into_string().unwrap());
            let mut files: Vec<String> = files.collect();
            files.sort();
            files
        }
    }

    fn make(backup: &Backup) -> Result<(), BackupError> {
        let version = |text| Version::parse(text).unwrap();
        let versions = (version("20260518000000"), version("20260519000000"));
        let access = DatabaseConfig {
            password: "secret".to_owned(),
            database: "hotel".to_owned(),
            ..DatabaseConfig::default()
        };
        backup.make(&access, versions, &["20260518000000".to_owned()])
    }

    #[test]
    fn a_copy_is_packed_and_goes_with_its_sum_and_the_oldest_go() {
        let desk = Desk::new("good");
        let backup = desk.backup("cat \"${1#--defaults-extra-file=}\"; echo \"$@\"");
        for _ in 0..3 {
            make(&backup).unwrap();
            thread::sleep(Duration::from_millis(20));
        }
        let copies = desk.copies();
        assert_eq!(
            copies.len(),
            6,
            "two copies of three files each: {copies:?}"
        );
        let archive = desk.0.join("copies").join(&copies[0]);
        assert_eq!(
            archive.metadata().unwrap().permissions().mode() & 0o777,
            0o600
        );
        let mut text = String::new();
        let mut packed = flate2::read::GzDecoder::new(File::open(&archive).unwrap());
        packed.read_to_string(&mut text).unwrap();
        assert!(
            text.contains("password=\"secret\""),
            "it was told in a file"
        );
        assert!(text.ends_with("--databases hotel\n"), "{text}");
        let sums = fs::read_to_string(desk.0.join("copies").join(&copies[2])).unwrap();
        assert_eq!(sums, format!("{}  {}\n", sum(&archive).unwrap(), copies[0]));
    }

    #[test]
    fn nothing_is_left_of_a_copy_that_was_not_made() {
        let desk = Desk::new("bad");
        for (program, is_right) in [
            (
                "echo half; echo no such user >&2; exit 2",
                (|error| matches!(error, BackupError::Failed(why) if why == "no such user"))
                    as fn(&BackupError) -> bool,
            ),
            ("exit 0", |error| matches!(error, BackupError::Failed(_))),
            ("exec sleep 30", |error| {
                matches!(error, BackupError::Late(_))
            }),
        ] {
            let backup = Backup {
                patience: Duration::from_millis(500),
                ..desk.backup(program)
            };
            let error = make(&backup).unwrap_err();
            assert!(is_right(&error), "{program}: {error}");
            assert_eq!(desk.copies(), [""; 0], "{program}");
        }
        let backup = Backup {
            program: "no-such-program".to_owned(),
            ..desk.backup("")
        };
        assert!(matches!(make(&backup), Err(BackupError::Program { .. })));
    }
}
