#[allow(unused_imports)]
use anyhow::{anyhow, Context, Result};
use std::path::Path;

#[cfg(target_os = "linux")]
use crate::constants::{PATH_EXE_BACKUP, PATH_EXE_PATCH_ID};
#[cfg(not(test))]
use crate::utils;
use crate::{
  constants::{PATH_CONFIG, PATH_EXE, PATH_OFFSETS},
  encoding::Encoding,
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

#[derive(Default, Deserialize)]
pub struct MainConfig {
  pub metadata: ConfigMetadata,
  pub settings: Settings,
}

#[derive(Default, Deserialize)]
pub struct ConfigMetadata {
  pub name: String,
}

#[derive(Default, Deserialize)]
pub struct Settings {
  pub log_level: usize,
  pub log_file: String,
  pub enable_search: bool,
  pub enable_translation: bool,
  pub watchdog: bool,
}

#[derive(Deserialize, Serialize)]
pub struct Offsets {
  pub metadata: OffsetsMetadata,
  pub offsets: Option<OffsetsValues>,
  pub symbols: Option<SymbolsValues>,
}

#[derive(Deserialize, Serialize)]
pub struct OffsetsMetadata {
  pub name: String,
  pub version: String,
  pub checksum: u32,
}

#[allow(dead_code)]
#[derive(Default, Deserialize, Serialize)]
pub struct OffsetsValues {
  pub string_copy_n: Option<usize>,
  pub string_append_n: Option<usize>,
  pub std_string_ctor: Option<usize>,
  pub addst: Option<usize>,
  pub addst_top: Option<usize>,
  pub addst_flag: Option<usize>,
  pub add_string: Option<usize>,
  pub separate_string: Option<usize>,
  pub add_markup_string: Option<usize>,
  pub standardstringentry: Option<usize>,
  pub simplify_string: Option<usize>,
  pub upper_case_string: Option<usize>,
  pub lower_case_string: Option<usize>,
  pub capitalize_string_words: Option<usize>,
  pub capitalize_string_first_word: Option<usize>,
  pub utf_input: Option<usize>,
}

#[allow(dead_code)]
#[derive(Deserialize, Serialize)]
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
  pub separate_string: Option<Vec<String>>,
  pub enabler: Option<Vec<String>>,
}

impl Config {
  pub fn new() -> Self {
    let checksum = Self::checksum(PATH_EXE).ok();
    #[cfg(not(test))]
    let main_config = Self::parse_toml::<MainConfig>(PATH_CONFIG).unwrap();
    #[cfg(test)]
    let main_config = Self::parse_toml::<MainConfig>(PATH_CONFIG).unwrap_or_default();
    let encoding = Encoding::new();
    let hook_version = match option_env!("HOOK_VERSION") {
      Some(version) => String::from(version),
      None => String::from("not-defined"),
    };

    let (offset_metadata, offset, symbol) = match (checksum, Self::parse_toml::<Offsets>(PATH_OFFSETS)) {
      (Some(valid_checksum), Ok(o)) if o.metadata.checksum == valid_checksum => {
        if Self::has_required_offsets(&o) {
          (o.metadata, o.offsets, o.symbols)
        } else {
          // Intentionally fail loudly instead of silently regenerating so outdated `offsets.toml`
          // files are surfaced after hook upgrades; replace or delete `offsets.toml` to regenerate.
          Self::unsupported_offsets(valid_checksum, "Offsets file is outdated or incomplete.")
        }
      }
      _ => Self::fallback_offsets(checksum),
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
    let (live_digest, live_crc) = Self::hash_file_sha256_and_crc32(exe_path)?;
    if let Some([original, previous, next]) = Self::read_patch_identity(patch_id_path) {
      if (live_digest == previous || live_digest == next) && live_digest != original {
        if let Ok((backup_digest, backup_crc)) = Self::hash_file_sha256_and_crc32(backup_path) {
          if backup_digest == original {
            return Ok(backup_crc);
          }
        }
      }
    }
    Ok(live_crc)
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
  fn hash_file_sha256_and_crc32(path: &Path) -> Result<([u8; 32], u32)> {
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let mut file = std::fs::File::open(path)?;
    let mut sha256 = Sha256::new();
    let mut crc32 = checksum::crc32::Crc32::new();
    let mut buf = [0u8; 65536];
    loop {
      let n = file.read(&mut buf)?;
      if n == 0 {
        break;
      }
      sha256.update(&buf[..n]);
      crc32.update(&buf[..n]);
    }
    crc32.finalize();
    let mut digest = [0u8; 32];
    digest.copy_from_slice(sha256.finalize().as_slice());
    Ok((digest, crc32.getsum()))
  }

  fn has_required_offsets(offsets: &Offsets) -> bool {
    #[cfg(target_os = "windows")]
    {
      offsets.offsets.as_ref().is_some_and(|o| {
        [
          o.string_copy_n,
          o.string_append_n,
          o.std_string_ctor,
          o.addst,
          o.addst_top,
          o.addst_flag,
          o.add_string,
          o.separate_string,
          o.add_markup_string,
          o.standardstringentry,
          o.simplify_string,
          o.upper_case_string,
          o.lower_case_string,
          o.capitalize_string_words,
          o.capitalize_string_first_word,
        ]
        .into_iter()
        .all(|v| v.is_some())
      })
    }
    #[cfg(target_os = "linux")]
    {
      let has_offsets = offsets.offsets.as_ref().is_some_and(|o| o.utf_input.is_some() && o.add_string.is_some());
      let has_symbols = offsets.symbols.as_ref().is_some_and(|s| {
        [
          s.enabler.as_ref(),
          s.std_string_append.as_ref(),
          s.std_string_assign.as_ref(),
          s.separate_string.as_ref(),
          s.addst.as_ref(),
          s.addst_top.as_ref(),
          s.addst_flag.as_ref(),
          s.standardstringentry.as_ref(),
          s.simplify_string.as_ref(),
          s.upper_case_string.as_ref(),
          s.lower_case_string.as_ref(),
          s.capitalize_string_words.as_ref(),
          s.capitalize_string_first_word.as_ref(),
        ]
        .into_iter()
        .all(|entry| entry.is_some_and(|v| v.len() >= 2 && !v[0].is_empty() && !v[1].is_empty()))
      });
      has_offsets && has_symbols
    }
  }

  fn fallback_offsets(checksum: Option<u32>) -> (OffsetsMetadata, Option<OffsetsValues>, Option<SymbolsValues>) {
    let checksum_val = checksum.unwrap_or(0);
    if let Ok((offsets, symbols)) = crate::offsets_search::find_fallback_offsets() {
      let metadata = OffsetsMetadata {
        name: String::from("dfint localization hook offsets (auto)"),
        version: String::from("auto-detected"),
        checksum: checksum_val,
      };
      if let Some(valid_checksum) = checksum {
        let cached = Offsets {
          metadata: OffsetsMetadata {
            name: metadata.name.clone(),
            version: metadata.version.clone(),
            checksum: valid_checksum,
          },
          offsets: Some(offsets),
          symbols,
        };
        if let Ok(serialized) = toml::to_string_pretty(&cached) {
          let tmp_path = format!("{PATH_OFFSETS}.tmp");
          if std::fs::write(&tmp_path, serialized).is_ok() {
            if std::fs::rename(&tmp_path, PATH_OFFSETS).is_err() {
              let _ = std::fs::remove_file(&tmp_path);
            }
          } else {
            let _ = std::fs::remove_file(&tmp_path);
          }
        }
        return (metadata, cached.offsets, cached.symbols);
      }
      return (metadata, Some(offsets), symbols);
    }

    Self::unsupported_offsets(
      checksum_val,
      format!("This DF version is not supported.\nDF checksum: 0x{:x}", checksum_val).as_str(),
    )
  }

  fn unsupported_offsets(
    checksum: u32,
    message: &str,
  ) -> (OffsetsMetadata, Option<OffsetsValues>, Option<SymbolsValues>) {
    #[cfg(not(test))]
    utils::message_box("dfint hook error", message, utils::MessageIconType::Error);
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
      let _ = std::fs::remove_dir_all(&dir);
      std::fs::create_dir(&dir).unwrap();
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

  fn crc32_of(path: &Path) -> u32 {
    Config::hash_file_sha256_and_crc32(path).unwrap().1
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

    let expected = crc32_of(&exe);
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
    let expected = crc32_of(&bak);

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
      crc32_of(&exe)
    );

    // Live matches original (unpatched)
    std::fs::write(&exe, orig_bytes).unwrap();
    assert_eq!(
      Config::resolve_linux_checksum(&exe, &bak, &patch_id).unwrap(),
      crc32_of(&exe)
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
      crc32_of(&exe)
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
      crc32_of(&exe)
    );

    // Corrupt / mismatched .bak
    std::fs::write(&bak, b"wrong-backup-bytes").unwrap();
    assert_eq!(
      Config::resolve_linux_checksum(&exe, &bak, &patch_id).unwrap(),
      crc32_of(&exe)
    );
  }
}

#[cfg(test)]
mod required_offsets_tests {
  use super::*;

  fn empty_offsets() -> Offsets {
    Offsets {
      metadata: OffsetsMetadata {
        name: String::from("test"),
        version: String::from("0.53.18"),
        checksum: 0x1234,
      },
      offsets: None,
      symbols: None,
    }
  }

  #[cfg(target_os = "linux")]
  #[test]
  fn linux_requires_utf_input_and_all_symbols() {
    let pair = || Some(vec![String::from("libg_src_lib.so"), String::from("sym")]);
    let mut offsets = empty_offsets();
    offsets.offsets = Some(OffsetsValues {
      utf_input: Some(0x38d),
      add_string: Some(0x6a2cc0),
      ..Default::default()
    });
    offsets.symbols = Some(SymbolsValues {
      addst: pair(),
      addst_top: pair(),
      addst_flag: pair(),
      standardstringentry: pair(),
      simplify_string: pair(),
      upper_case_string: pair(),
      lower_case_string: pair(),
      capitalize_string_words: pair(),
      capitalize_string_first_word: pair(),
      std_string_append: pair(),
      std_string_assign: pair(),
      separate_string: pair(),
      enabler: pair(),
    });
    assert!(Config::has_required_offsets(&offsets));

    // Missing utf_input
    offsets.offsets.as_mut().unwrap().utf_input = None;
    assert!(!Config::has_required_offsets(&offsets));
    offsets.offsets.as_mut().unwrap().utf_input = Some(0x38d);

    // Missing add_string
    offsets.offsets.as_mut().unwrap().add_string = None;
    assert!(!Config::has_required_offsets(&offsets));
    offsets.offsets.as_mut().unwrap().add_string = Some(0x6a2cc0);

    // Missing symbol
    let orig_addst = offsets.symbols.as_mut().unwrap().addst.take();
    assert!(!Config::has_required_offsets(&offsets));

    // Malformed symbol entry (< 2 elements)
    offsets.symbols.as_mut().unwrap().addst = Some(vec![String::from("libg_src_lib.so")]);
    assert!(!Config::has_required_offsets(&offsets));

    offsets.symbols.as_mut().unwrap().addst = orig_addst;
    assert!(Config::has_required_offsets(&offsets));
  }

  #[cfg(target_os = "windows")]
  #[test]
  fn windows_requires_all_hook_offsets() {
    let mut offsets = empty_offsets();
    offsets.offsets = Some(OffsetsValues {
      string_copy_n: Some(1),
      string_append_n: Some(2),
      std_string_ctor: Some(3),
      addst: Some(4),
      addst_top: Some(5),
      addst_flag: Some(16),
      add_string: Some(14),
      separate_string: Some(15),
      add_markup_string: Some(17),
      standardstringentry: Some(6),
      simplify_string: Some(7),
      upper_case_string: Some(8),
      lower_case_string: Some(9),
      capitalize_string_words: Some(10),
      capitalize_string_first_word: Some(11),
      utf_input: None,
    });
    assert!(Config::has_required_offsets(&offsets));

    offsets.offsets.as_mut().unwrap().addst = None;
    assert!(!Config::has_required_offsets(&offsets));
  }
}
