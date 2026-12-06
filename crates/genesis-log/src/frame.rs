//! Crc-framed append-only files.
//!
//! File layout: an 8-byte magic that names the file kind, then frames:
//! `len: u32 LE | payload: len bytes | crc32c(len bytes ‖ payload): u32 LE`.
//!
//! After a power cut the last frame may be cut short or filled with zeros.
//! Such a *torn tail* is expected and is cut off on recovery. A bad frame
//! followed by more data is *corruption* and is never cut silently.

use std::fs::{File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Largest payload accepted, as a guard against garbage lengths.
pub const MAX_FRAME: u32 = 64 << 20;

#[derive(Debug, thiserror::Error)]
pub enum LogError {
    #[error("ошибка ввода-вывода ({path}): {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path}: это не файл нужного вида (ожидалась метка {expected})")]
    BadMagic { path: PathBuf, expected: String },
    #[error("{path}: повреждённая запись по смещению {offset}, после неё есть данные")]
    Corrupt { path: PathBuf, offset: u64 },
    #[error("{path}: файл уже существует")]
    Exists { path: PathBuf },
    #[error(
        "{path}: запись в {len} байт больше предела в 64 МиБ; такую запись не прочитает ни одна версия программы, \
         поэтому она не записана"
    )]
    TooLarge { path: PathBuf, len: u64 },
}

/// Refuses a payload no reader would accept: one above [`MAX_FRAME`].
pub fn check_len(path: &Path, len: usize) -> Result<(), LogError> {
    if len as u64 > u64::from(MAX_FRAME) {
        return Err(LogError::TooLarge { path: path.to_path_buf(), len: len as u64 });
    }
    Ok(())
}

fn io_err(path: &Path) -> impl FnOnce(io::Error) -> LogError + '_ {
    move |source| LogError::Io { path: path.to_path_buf(), source }
}

fn checksum(len: &[u8; 4], payload: &[u8]) -> u32 {
    crc32c::crc32c_append(crc32c::crc32c(len), payload)
}

/// Encodes one frame.
pub fn encode(payload: &[u8]) -> Vec<u8> {
    let len = (payload.len() as u32).to_le_bytes();
    let mut out = Vec::with_capacity(payload.len() + 8);
    out.extend_from_slice(&len);
    out.extend_from_slice(payload);
    out.extend_from_slice(&checksum(&len, payload).to_le_bytes());
    out
}

/// What reading a log found at its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadOutcome {
    /// The file ends on a frame boundary.
    Clean,
    /// The last `bytes` bytes, from `offset`, are an incomplete frame.
    TornTail { offset: u64, bytes: u64 },
}

/// Streams frames from a log file.
pub struct FrameReader {
    path: PathBuf,
    reader: BufReader<File>,
    file_len: u64,
    offset: u64,
    outcome: Option<ReadOutcome>,
}

impl FrameReader {
    pub fn open(path: &Path, magic: &[u8; 8]) -> Result<Self, LogError> {
        let file = File::open(path).map_err(io_err(path))?;
        let file_len = file.metadata().map_err(io_err(path))?.len();
        let mut reader = BufReader::with_capacity(1 << 16, file);
        let mut head = [0u8; 8];
        if file_len < 8 || reader.read_exact(&mut head).is_err() || &head != magic {
            return Err(LogError::BadMagic {
                path: path.to_path_buf(),
                expected: String::from_utf8_lossy(magic).into_owned(),
            });
        }
        Ok(Self { path: path.to_path_buf(), reader, file_len, offset: 8, outcome: None })
    }

    /// Opens a log and starts reading at `offset`, which must be where a
    /// frame begins (an offset an earlier pass over the same file gave).
    /// Nothing before it is read.
    pub fn open_at(path: &Path, magic: &[u8; 8], offset: u64) -> Result<Self, LogError> {
        let mut reader = Self::open(path, magic)?;
        let offset = offset.clamp(8, reader.file_len);
        reader.reader.seek(SeekFrom::Start(offset)).map_err(io_err(path))?;
        reader.offset = offset;
        Ok(reader)
    }

    /// Offset of the next frame.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// How the file ended; known once [`FrameReader::next_frame`] returned `None`.
    pub fn outcome(&self) -> Option<ReadOutcome> {
        self.outcome
    }

    /// The next payload, `None` at the end (clean or torn).
    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>, LogError> {
        let mut payload = Vec::new();
        Ok(self.next_into(&mut payload)?.then_some(payload))
    }

    /// Reads the next payload into `payload` (its old content is dropped,
    /// its memory reused): a pass over a long log allocates nothing per
    /// frame. `false` at the end (clean or torn).
    pub fn next_into(&mut self, payload: &mut Vec<u8>) -> Result<bool, LogError> {
        payload.clear();
        if self.outcome.is_some() {
            return Ok(false);
        }
        let start = self.offset;
        let remaining = self.file_len - start;
        if remaining == 0 {
            self.outcome = Some(ReadOutcome::Clean);
            return Ok(false);
        }
        let torn = |s: &mut Self| {
            s.outcome = Some(ReadOutcome::TornTail { offset: start, bytes: remaining });
            Ok(false)
        };
        if remaining < 8 {
            return torn(self);
        }
        let mut len_bytes = [0u8; 4];
        self.reader.read_exact(&mut len_bytes).map_err(io_err(&self.path))?;
        let len = u32::from_le_bytes(len_bytes);
        if len == 0 || len > MAX_FRAME {
            return if self.rest_is_zero()? { torn(self) } else { self.corrupt(start) };
        }
        let total = 8 + u64::from(len);
        if total > remaining {
            return torn(self);
        }
        payload.resize(len as usize, 0);
        self.reader.read_exact(payload).map_err(io_err(&self.path))?;
        let mut crc = [0u8; 4];
        self.reader.read_exact(&mut crc).map_err(io_err(&self.path))?;
        if u32::from_le_bytes(crc) != checksum(&len_bytes, payload) {
            // A bad last frame is a torn write; a bad frame in the middle is not.
            return if total == remaining || self.rest_is_zero()? { torn(self) } else { self.corrupt(start) };
        }
        self.offset += total;
        Ok(true)
    }

    fn rest_is_zero(&mut self) -> Result<bool, LogError> {
        let mut buf = [0u8; 8192];
        loop {
            let n = self.reader.read(&mut buf).map_err(io_err(&self.path))?;
            if n == 0 {
                return Ok(true);
            }
            if buf[..n].iter().any(|b| *b != 0) {
                return Ok(false);
            }
        }
    }

    fn corrupt(&mut self, offset: u64) -> Result<bool, LogError> {
        Err(LogError::Corrupt { path: self.path.clone(), offset })
    }
}

/// Appends frames to a log file.
pub struct FrameWriter {
    path: PathBuf,
    writer: BufWriter<File>,
    len: u64,
}

impl FrameWriter {
    /// Creates a new, empty log. Fails if the file exists.
    pub fn create(path: &Path, magic: &[u8; 8]) -> Result<Self, LogError> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                LogError::Exists { path: path.to_path_buf() }
            } else {
                LogError::Io { path: path.to_path_buf(), source: e }
            }
        })?;
        file.write_all(magic).map_err(io_err(path))?;
        file.sync_all().map_err(io_err(path))?;
        crate::atomic::sync_parent(path)?;
        Ok(Self { path: path.to_path_buf(), writer: BufWriter::with_capacity(1 << 16, file), len: 8 })
    }

    /// Opens an existing log for appending at `valid_len`, cutting off
    /// anything after it (a torn tail found by [`FrameReader`]).
    pub fn open_at(path: &Path, valid_len: u64) -> Result<Self, LogError> {
        let mut file = OpenOptions::new().write(true).open(path).map_err(io_err(path))?;
        let len = file.metadata().map_err(io_err(path))?.len();
        if len != valid_len {
            file.set_len(valid_len).map_err(io_err(path))?;
            file.sync_all().map_err(io_err(path))?;
        }
        file.seek(SeekFrom::Start(valid_len)).map_err(io_err(path))?;
        Ok(Self { path: path.to_path_buf(), writer: BufWriter::with_capacity(1 << 16, file), len: valid_len })
    }

    /// Opens a log and reads every frame, cutting a torn tail.
    /// Returns the writer, all payloads and what was cut.
    pub fn recover(path: &Path, magic: &[u8; 8]) -> Result<(Self, Vec<Vec<u8>>, ReadOutcome), LogError> {
        let mut reader = FrameReader::open(path, magic)?;
        let mut frames = Vec::new();
        while let Some(f) = reader.next_frame()? {
            frames.push(f);
        }
        let outcome = reader.outcome().unwrap_or(ReadOutcome::Clean);
        let writer = Self::open_at(path, reader.offset())?;
        Ok((writer, frames, outcome))
    }

    pub fn append(&mut self, payload: &[u8]) -> Result<(), LogError> {
        check_len(&self.path, payload.len())?;
        let frame = encode(payload);
        self.writer.write_all(&frame).map_err(io_err(&self.path))?;
        self.len += frame.len() as u64;
        Ok(())
    }

    /// Pushes buffered frames to the operating system.
    pub fn flush(&mut self) -> Result<(), LogError> {
        self.writer.flush().map_err(io_err(&self.path))
    }

    /// Flushes and waits until the data is on disk.
    pub fn sync(&mut self) -> Result<(), LogError> {
        self.flush()?;
        self.writer.get_ref().sync_data().map_err(io_err(&self.path))
    }

    /// Cuts the log back to `len` bytes (used to drop entries a replay
    /// could not reproduce).
    pub fn truncate(&mut self, len: u64) -> Result<(), LogError> {
        self.flush()?;
        let file = self.writer.get_mut();
        file.set_len(len).map_err(io_err(&self.path))?;
        file.seek(SeekFrom::Start(len)).map_err(io_err(&self.path))?;
        file.sync_all().map_err(io_err(&self.path))?;
        self.len = len;
        Ok(())
    }

    /// Closes the file without writing buffered frames, as a crash would.
    pub fn discard(self) {
        let (_file, _lost) = self.writer.into_parts();
    }

    /// Bytes in the file, including buffered ones.
    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len <= 8
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const MAGIC: &[u8; 8] = b"GNTEST01";

    fn write_frames(path: &Path, n: usize) -> u64 {
        let mut w = FrameWriter::create(path, MAGIC).unwrap();
        for i in 0..n {
            w.append(format!("record {i}").as_bytes()).unwrap();
        }
        w.sync().unwrap();
        w.len()
    }

    fn read_all(path: &Path) -> Result<(Vec<Vec<u8>>, ReadOutcome), LogError> {
        let mut r = FrameReader::open(path, MAGIC)?;
        let mut v = Vec::new();
        while let Some(f) = r.next_frame()? {
            v.push(f);
        }
        Ok((v, r.outcome().unwrap()))
    }

    fn append_raw(path: &Path, bytes: &[u8]) {
        let mut f = OpenOptions::new().append(true).open(path).unwrap();
        f.write_all(bytes).unwrap();
    }

    #[test]
    fn roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.log");
        write_frames(&p, 5);
        let (frames, outcome) = read_all(&p).unwrap();
        assert_eq!(frames.len(), 5);
        assert_eq!(frames[3], b"record 3");
        assert_eq!(outcome, ReadOutcome::Clean);
    }

    #[test]
    fn torn_tails_are_cut() {
        let full = encode(b"the lost record");
        let cases: Vec<Vec<u8>> = vec![
            full[..3].to_vec(),  // part of the length
            full[..10].to_vec(), // part of the payload
            {
                let mut f = full.clone();
                let n = f.len();
                f[n - 1] ^= 0xFF;
                f
            }, // bad crc at the end
            vec![0u8; 4096],     // zeros after a crash
        ];
        for tail in cases {
            let dir = tempfile::tempdir().unwrap();
            let p = dir.path().join("a.log");
            let good_len = write_frames(&p, 3);
            append_raw(&p, &tail);
            let (mut w, frames, outcome) = FrameWriter::recover(&p, MAGIC).unwrap();
            assert_eq!(frames.len(), 3);
            assert!(matches!(outcome, ReadOutcome::TornTail { offset, .. } if offset == good_len));
            assert_eq!(fs::metadata(&p).unwrap().len(), good_len);
            w.append(b"after recovery").unwrap();
            w.sync().unwrap();
            let (frames, outcome) = read_all(&p).unwrap();
            assert_eq!(frames.len(), 4);
            assert_eq!(frames[3], b"after recovery");
            assert_eq!(outcome, ReadOutcome::Clean);
        }
    }

    #[test]
    fn corruption_in_the_middle_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.log");
        write_frames(&p, 5);
        let mut bytes = fs::read(&p).unwrap();
        bytes[8 + 6] ^= 0x01; // inside the first payload
        fs::write(&p, &bytes).unwrap();
        assert!(matches!(read_all(&p), Err(LogError::Corrupt { offset: 8, .. })));
        assert!(matches!(FrameWriter::recover(&p, MAGIC), Err(LogError::Corrupt { .. })));
    }

    #[test]
    fn a_record_above_the_limit_is_refused_and_nothing_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("log");
        let len = write_frames(&path, 2);
        let mut w = FrameWriter::open_at(&path, len).unwrap();
        let huge = vec![7u8; MAX_FRAME as usize + 1];
        let err = w.append(&huge).unwrap_err();
        assert!(matches!(err, LogError::TooLarge { len, .. } if len == u64::from(MAX_FRAME) + 1), "{err}");
        assert!(err.to_string().contains("больше предела в 64 МиБ"), "{err}");
        // A record of exactly the limit is one a reader accepts.
        assert!(check_len(&path, MAX_FRAME as usize).is_ok());
        w.sync().unwrap();
        assert_eq!(w.len(), len);
        assert_eq!(read_all(&path).unwrap().0.len(), 2);
    }

    #[test]
    fn reading_can_start_at_a_known_frame() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("log");
        write_frames(&path, 5);
        let mut r = FrameReader::open(&path, MAGIC).unwrap();
        r.next_frame().unwrap();
        r.next_frame().unwrap();
        let third = r.offset();
        let mut from = FrameReader::open_at(&path, MAGIC, third).unwrap();
        let mut buf = Vec::new();
        let mut seen = Vec::new();
        while from.next_into(&mut buf).unwrap() {
            seen.push(String::from_utf8(buf.clone()).unwrap());
        }
        assert_eq!(seen, ["record 2", "record 3", "record 4"]);
        assert_eq!(from.outcome(), Some(ReadOutcome::Clean));
        // At the very end there is nothing to read.
        let mut end = FrameReader::open_at(&path, MAGIC, from.offset()).unwrap();
        assert!(end.next_frame().unwrap().is_none());
    }

    #[test]
    fn wrong_magic_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.log");
        write_frames(&p, 1);
        assert!(matches!(FrameReader::open(&p, b"GNOTHER1"), Err(LogError::BadMagic { .. })));
        assert!(matches!(FrameWriter::create(&p, MAGIC), Err(LogError::Exists { .. })));
    }
}
