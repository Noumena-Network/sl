/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

//! Measurement based on procfs (/proc)

use std::fs::File;
use std::io::Read;
use std::path::Path;

use super::Bytes;
use super::Measure;

/// Measure IO.
pub struct IO {
    rchar: u64,
    wchar: u64,
}

#[derive(Debug)]
struct IOSnapshot {
    rchar: u64,
    wchar: u64,
    rchar_overhead: u64,
}

const MAX_PROC_IO_BYTES: u64 = 64 * 1024;

fn read_io_text(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|_| "(no data)".to_string())?;
    let mut reader = file.take(MAX_PROC_IO_BYTES + 1);
    let mut io_str = String::new();
    reader
        .read_to_string(&mut io_str)
        .map_err(|_| "(no data)".to_string())?;
    if io_str.len() as u64 > MAX_PROC_IO_BYTES {
        return Err("(no data)".to_string());
    }
    Ok(io_str)
}

fn read_io_from_path(path: &Path) -> Result<IOSnapshot, String> {
    let io_str = read_io_text(path)?;
    let mut rchar: u64 = 0;
    let mut wchar: u64 = 0;
    const RCHAR_PREFIX: &str = "rchar: ";
    const WCHAR_PREFIX: &str = "wchar: ";
    for line in io_str.lines() {
        if let Some(suffix) = line.strip_prefix(RCHAR_PREFIX) {
            rchar += suffix
                .parse::<u64>()
                .map_err(|_| "unexpected rchar".to_string())?;
        } else if let Some(suffix) = line.strip_prefix(WCHAR_PREFIX) {
            wchar += suffix
                .parse::<u64>()
                .map_err(|_| "unexpected wchar".to_string())?;
        }
    }
    // Reading io has side effect on rchar. Record it.
    let rchar_overhead = io_str.len() as u64;
    Ok(IOSnapshot {
        rchar,
        wchar,
        rchar_overhead,
    })
}

fn read_io() -> Result<IOSnapshot, String> {
    read_io_from_path(Path::new("/proc/self/io"))
}

impl Measure for IO {
    type FuncOutput = ();

    fn measure(mut func: impl FnMut()) -> Result<Self, String> {
        let before = read_io()?;
        func();
        let after = read_io()?;
        let rchar = after.rchar - before.rchar - before.rchar_overhead;
        let wchar = after.wchar - before.wchar;
        Ok(Self { rchar, wchar })
    }

    fn merge(self, rhs: Self) -> Self {
        Self {
            rchar: self.rchar.max(rhs.rchar),
            wchar: self.wchar.max(rhs.wchar),
        }
    }

    fn need_more(&self) -> bool {
        false
    }

    fn to_string(&self) -> String {
        format!(
            "{}/{}",
            Bytes(self.rchar).to_string(),
            Bytes(self.wchar).to_string()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_io_from_path_rejects_oversized_input() {
        let path = std::env::temp_dir().join(format!(
            "sapling-minibench-procfs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system time")
                .as_nanos(),
        ));
        std::fs::write(&path, vec![b'x'; MAX_PROC_IO_BYTES as usize + 1]).unwrap();

        assert_eq!(read_io_from_path(&path), Err("(no data)".to_string()));

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_io() {
        if let Ok(io) = IO::measure(|| {}) {
            // The test runner can run things in multi-thread and breaks the measurement here :/
            if io.rchar == 0 && io.wchar == 0 {
                assert_eq!(io.to_string(), "      0 B /      0 B ");
            }
        }
    }
}
