#[allow(unused_imports)]
use anyhow::{anyhow, Context, Result};
use std::path::Path;

#[cfg(target_os = "linux")]
use crate::constants::{PATH_EXE_BACKUP, PATH_EXE_PATCH_ID};
use crate::{
  constants::{PATH_CONFIG, PATH_EXE, PATH_OFFSETS},
  encoding::Encoding,
  utils,
};

#[static_init::dynamic]
pub static CONFIG: Config = Config::new();

#[allow(dead_code)]
pub struct Config {
  pub metadata: ConfigMetadata,
  pub settings: Settings,
  pub offset_metadata: OffsetsMetadata,
  pub offset: Option<OffsetsValues>,
  pub symbol: Option<SymbolsValues>,
  pub hook_version: String,
  pub encoding: Encoding,
}

#[derive(Deserialize)]
pub struct MainConfig {
  pub metadata: ConfigMetadata,
  pub settings: Settings,
}

#[derive(Deserialize)]
pub struct ConfigMetadata {
  pub name: String,
}

#[derive(Deserialize)]
pub struct Settings {
  pub log_level: usize,
  pub log_file: String,
  pub enable_search: bool,
  pub enable_translation: bool,
  pub watchdog: bool,
}

#[derive(Deserialize)]
pub struct Offsets {
  pub metadata: OffsetsMetadata,
  pub offsets: Option<OffsetsValues>,
  pub symbols: Option<SymbolsValues>,
}

#[derive(Deserialize)]
pub struct OffsetsMetadata {
  pub name: String,
  pub version: String,
  pub checksum: u32,
}

#[allow(dead_code)]
#[derive(Deserialize)]
pub struct OffsetsValues {
  pub string_copy_n: Option<usize>,
  pub string_append_n: Option<usize>,
  pub std_string_ctor: Option<usize>,
  pub addst: Option<usize>,
  pub addst_top: Option<usize>,
  pub addst_flag: Option<usize>,
  pub standardstringentry: Option<usize>,
  pub simplify_string: Option<usize>,
  pub upper_case_string: Option<usize>,
  pub lower_case_string: Option<usize>,
  pub capitalize_string_words: Option<usize>,
  pub capitalize_string_first_word: Option<usize>,
  pub utf_input: Option<usize>,
}

#[allow(dead_code)]
#[derive(Deserialize)]
pub struct SymbolsValues {
  pub addst: Option<Vec<String>>,
  pub addst_top: Option<Vec<String>>,
  pub addst_flag: Option<Vec<String>>,
  pub standardstringentry: Option<Vec<String>>,
  pub simplify_string: Option<Vec<String>>,
  pub upper_case_string: Option<Vec<String>>,
  pub lower_case_string: Option<Vec<String>>,
  pub capitalize_string_words: Option<Vec<String>>,
  pub capitalize_string_first_word: Option<Vec<String>>,
  pub std_string_append: Option<Vec<String>>,
  pub std_string_assign: Option<Vec<String>>,
  pub enabler: Option<Vec<String>>,
}

impl Config {
  pub fn new() -> Self {
    let checksum = Self::checksum(PATH_EXE).unwrap_or(0);
    let main_config = Self::parse_toml::<MainConfig>(PATH_CONFIG).unwrap();
    let encoding = Encoding::new();
    let hook_version = match option_env!("HOOK_VERSION") {
      Some(version) => String::from(version),
      None => String::from("not-defined"),
    };

    let (offset_metadata, offset, symbol) = match Self::parse_toml::<Offsets>(PATH_OFFSETS) {
      Ok(o) if o.metadata.checksum == checksum => (o.metadata, o.offsets, o.symbols),
      _ => {
        utils::message_box(
          "dfint hook error",
          format!("This DF version is not supported.\nDF checksum: 0x{:x}", checksum).as_str(),
          utils::MessageIconType::Error,
        );
        (
          OffsetsMetadata {
            name: String::from("not found"),
            version: String::from("not found"),
            checksum,
          },
          None,
          None,
        )
      }
    };

    Self {
      metadata: main_config.metadata,
      settings: main_config.settings,
      offset_metadata,
      offset,
      symbol,
      hook_version,
      encoding,
    }
  }

  #[cfg(target_os = "windows")]
  fn checksum(path: &str) -> Result<u32> {
    use exe::{VecPE, PE};
    let pefile = VecPE::from_disk_file(Path::new(path))?;
    Ok(pefile.get_nt_headers_64()?.file_header.time_date_stamp)
  }

  #[cfg(target_os = "linux")]
  fn checksum(path: &str) -> Result<u32> {
    Self::resolve_linux_checksum(
      Path::new(path),
      Path::new(PATH_EXE_BACKUP),
      Path::new(PATH_EXE_PATCH_ID),
    )
  }

  #[cfg(target_os = "linux")]
  fn resolve_linux_checksum(exe_path: &Path, backup_path: &Path, patch_id_path: &Path) -> Result<u32> {
    if let Some([original, previous, next]) = Self::read_patch_identity(patch_id_path) {
      if let Ok(live_digest) = Self::sha256_file(exe_path) {
        if (live_digest == previous || live_digest == next) && live_digest != original {
          if let Ok(backup_digest) = Self::sha256_file(backup_path) {
            if backup_digest == original {
              if let Ok(crc) = Self::crc32_file(backup_path) {
                return Ok(crc);
              }
            }
          }
        }
      }
    }
    Self::crc32_file(exe_path)
  }

  #[cfg(target_os = "linux")]
  fn read_patch_identity(path: &Path) -> Option<[[u8; 32]; 3]> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() != 96 {
      return None;
    }
    let mut digests = [[0u8; 32]; 3];
    for (digest, chunk) in digests.iter_mut().zip(bytes.chunks_exact(32)) {
      digest.copy_from_slice(chunk);
    }
    Some(digests)
  }

  #[cfg(target_os = "linux")]
  fn sha256_file(path: &Path) -> Result<[u8; 32]> {
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
      let n = file.read(&mut buf)?;
      if n == 0 {
        break;
      }
      hasher.update(&buf[..n]);
    }
    let mut digest = [0u8; 32];
    digest.copy_from_slice(hasher.finalize().as_slice());
    Ok(digest)
  }

  #[cfg(target_os = "linux")]
  fn crc32_file(path: &Path) -> Result<u32> {
    let path_str = path.to_str().context("Non-UTF8 executable path")?;
    let mut crc = checksum::crc::Crc::new(path_str);
    match crc.checksum() {
      Ok(checksum) => Ok(checksum.crc32),
      Err(e) => Err(anyhow!("Checksum error {:?}", e).into()),
    }
  }

  fn parse_toml<T: for<'de> serde::Deserialize<'de>>(path: &str) -> Result<T> {
    let content = std::fs::read_to_string(Path::new(path))?;
    let data: T = toml::from_str(content.as_str())?;
    Ok(data)
  }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
  use super::*;
  use sha2::{Digest, Sha256};
  use std::path::PathBuf;
  use std::sync::atomic::{AtomicU64, Ordering};

  static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

  struct TempDir(PathBuf);

  impl TempDir {
    fn new() -> Self {
      let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
      let dir = std::env::temp_dir().join(format!("dfint_hook_test_{}_{}", std::process::id(), id));
      std::fs::create_dir_all(&dir).unwrap();
      Self(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
      self.0.join(name)
    }
  }

  impl Drop for TempDir {
    fn drop(&mut self) {
      let _ = std::fs::remove_dir_all(&self.0);
    }
  }

  fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    out.copy_from_slice(Sha256::digest(data).as_slice());
    out
  }

  fn write_patch_id(path: &Path, original: [u8; 32], previous: [u8; 32], next: [u8; 32]) {
    let mut buf = Vec::with_capacity(96);
    buf.extend_from_slice(&original);
    buf.extend_from_slice(&previous);
    buf.extend_from_slice(&next);
    std::fs::write(path, buf).unwrap();
  }

  #[test]
  fn no_patch_id_uses_live_exe() {
    let dir = TempDir::new();
    let exe = dir.path("dwarfort");
    let bak = dir.path("dwarfort.bak");
    let patch_id = dir.path("dwarfort.bak.patch-id");

    std::fs::write(&exe, b"live-binary").unwrap();
    std::fs::write(&bak, b"backup-binary").unwrap();

    let expected = Config::crc32_file(&exe).unwrap();
    let actual = Config::resolve_linux_checksum(&exe, &bak, &patch_id).unwrap();
    assert_eq!(actual, expected);
  }

  #[test]
  fn valid_patch_id_uses_backup_crc32() {
    let dir = TempDir::new();
    let exe = dir.path("dwarfort");
    let bak = dir.path("dwarfort.bak");
    let patch_id = dir.path("dwarfort.bak.patch-id");

    let orig_bytes = b"original-dwarfort";
    let prev_bytes = b"patched-v1-dwarfort";
    let next_bytes = b"patched-v2-dwarfort";

    std::fs::write(&bak, orig_bytes).unwrap();
    let expected = Config::crc32_file(&bak).unwrap();

    // Case 1: live matches `next`
    std::fs::write(&exe, next_bytes).unwrap();
    write_patch_id(
      &patch_id,
      sha256_bytes(orig_bytes),
      sha256_bytes(prev_bytes),
      sha256_bytes(next_bytes),
    );
    assert_eq!(Config::resolve_linux_checksum(&exe, &bak, &patch_id).unwrap(), expected);

    // Case 2: live matches `previous`
    std::fs::write(&exe, prev_bytes).unwrap();
    assert_eq!(Config::resolve_linux_checksum(&exe, &bak, &patch_id).unwrap(), expected);
  }

  #[test]
  fn stale_patch_id_falls_back_to_live_exe() {
    let dir = TempDir::new();
    let exe = dir.path("dwarfort");
    let bak = dir.path("dwarfort.bak");
    let patch_id = dir.path("dwarfort.bak.patch-id");

    let orig_bytes = b"original-dwarfort";
    let patched_bytes = b"patched-dwarfort";
    let updated_bytes = b"steam-updated-dwarfort";

    std::fs::write(&bak, orig_bytes).unwrap();
    write_patch_id(
      &patch_id,
      sha256_bytes(orig_bytes),
      sha256_bytes(patched_bytes),
      sha256_bytes(patched_bytes),
    );

    // Live matches neither previous nor next (e.g. Steam updated the binary)
    std::fs::write(&exe, updated_bytes).unwrap();
    assert_eq!(
      Config::resolve_linux_checksum(&exe, &bak, &patch_id).unwrap(),
      Config::crc32_file(&exe).unwrap()
    );

    // Live matches original (unpatched)
    std::fs::write(&exe, orig_bytes).unwrap();
    assert_eq!(
      Config::resolve_linux_checksum(&exe, &bak, &patch_id).unwrap(),
      Config::crc32_file(&exe).unwrap()
    );
  }

  #[test]
  fn invalid_patch_id_length_falls_back_to_live_exe() {
    let dir = TempDir::new();
    let exe = dir.path("dwarfort");
    let bak = dir.path("dwarfort.bak");
    let patch_id = dir.path("dwarfort.bak.patch-id");

    std::fs::write(&exe, b"live-binary").unwrap();
    std::fs::write(&bak, b"backup-binary").unwrap();
    std::fs::write(&patch_id, b"too-short").unwrap();

    assert_eq!(
      Config::resolve_linux_checksum(&exe, &bak, &patch_id).unwrap(),
      Config::crc32_file(&exe).unwrap()
    );
  }

  #[test]
  fn corrupt_or_missing_backup_falls_back_to_live_exe() {
    let dir = TempDir::new();
    let exe = dir.path("dwarfort");
    let bak = dir.path("dwarfort.bak");
    let patch_id = dir.path("dwarfort.bak.patch-id");

    let orig_bytes = b"original-dwarfort";
    let next_bytes = b"patched-dwarfort";

    std::fs::write(&exe, next_bytes).unwrap();
    write_patch_id(
      &patch_id,
      sha256_bytes(orig_bytes),
      sha256_bytes(orig_bytes),
      sha256_bytes(next_bytes),
    );

    // Missing .bak
    assert_eq!(
      Config::resolve_linux_checksum(&exe, &bak, &patch_id).unwrap(),
      Config::crc32_file(&exe).unwrap()
    );

    // Corrupt / mismatched .bak
    std::fs::write(&bak, b"wrong-backup-bytes").unwrap();
    assert_eq!(
      Config::resolve_linux_checksum(&exe, &bak, &patch_id).unwrap(),
      Config::crc32_file(&exe).unwrap()
    );
  }
}
