use anyhow::{anyhow, Result};
use std::path::Path;

use crate::pattern::scan_patterns;
use crate::{read_file_range, read_u16_le, read_u32_le, OffsetsValues};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternId {
  StringCopyN,
  StringAppendN,
  StdStringCtor,
  Addst,
  AddstTop,
  AddstFlag,
  AddString,
  StandardStringEntry,
  UpperCaseString,
  LowerCaseString,
  CapitalizeStringWords,
  CapitalizeStringFirstWord,
}

const RAW_PATTERNS: &[(PatternId, usize, &str)] = &[
  (
    PatternId::StringCopyN,
    1,
    "48 89 5c 24 ?? 48 89 6c 24 ?? 56 57 41 57 48 83 ec ?? 48 8b 69 ?? 49 8b f0 4c 8b fa 48 8b d9 4c 3b c5 77 ?? 48 8b f9 48 83 fd ?? 76 ?? 48 8b 39 48 89 71 ?? 48 8b cf e8 ?? ?? ?? ?? c6 04 37 ?? e9 ?? ?? ?? ??",
  ),
  (
    PatternId::StringAppendN,
    1,
    "48 89 5c 24 ?? 55 56 57 41 55 41 56 48 83 ec ?? 48 8b 69 ?? 49 8b f0 4c 8b 71 ?? 48 8b c5 49 2b c6 4c 8b ea 48 8b f9 4c 3b c0 77 ??",
  ),
  (
    PatternId::StdStringCtor,
    1,
    "48 89 6c 24 ?? 48 89 74 24 ?? 48 89 7c 24 ?? 41 56 48 83 ec ?? 48 bd ?? ?? ?? ?? ?? ?? ?? ?? 49 8b f8 4c 8b f2 48 8b f1 4c 3b c5 0f 87 ?? ?? ?? ?? 49 83 f8 ?? 77 ?? 4c 89 41 ?? 48 c7 41 ?? ?? ?? ?? ?? e8 ?? ?? ?? ?? c6 04 37 ?? eb ??",
  ),
  (
    PatternId::Addst,
    1,
    "40 53 56 57 48 83 ec ?? 48 8b 05 ?? ?? ?? ?? 48 33 c4 48 89 44 24 ?? 49 63 d9 48 8b f9 48 83 7a ?? ?? 0f 84 ?? ?? ?? ?? 48 8d 4c 24 ?? e8 ?? ?? ?? ?? 90 48 8b 4c 24 ?? 85 db 74 ?? 48 3b cb 76 ?? 8b d3 48 8d 4c 24 ?? e8 ?? ?? ?? ?? 48 8b 4c 24 ?? 33 f6 8b de 48 85 c9 74 ?? 0f 1f 44 ?? ?? 8b 87 ?? ?? ?? ?? 3b 05 ?? ?? ?? ?? 7d ?? 85 c0 79 ?? 2b d8 89 b7 ?? ?? ?? ?? 48 63 c3 48 3b c1 73 ??",
  ),
  (
    PatternId::AddstTop,
    1,
    "48 89 5c 24 ?? 48 89 74 24 ?? 57 48 83 ec ?? 48 8b 05 ?? ?? ?? ?? 48 33 c4 48 89 44 24 ?? 48 8b f9 48 83 7a ?? ?? 74 ?? 48 8d 4c 24 ?? e8 ?? ?? ?? ?? 90 33 f6 8b de 48 8b 4c 24 ?? 48 85 c9 74 ?? 8b 87 ?? ?? ?? ?? 3b 05 ?? ?? ?? ?? 7d ?? 85 c0 79 ?? 2b d8 89 b7 ?? ?? ?? ?? 48 63 c3 48 3b c1 73 ??",
  ),
  (
    PatternId::AddstFlag,
    1,
    "48 89 5c 24 ?? 55 56 57 48 83 ec ?? 48 8b 05 ?? ?? ?? ?? 48 33 c4 48 89 44 24 ?? 49 63 d9 48 8b f9 48 83 7a ?? ?? 0f 84 ?? ?? ?? ?? 48 8d 4c 24 ?? e8 ?? ?? ?? ?? 90 48 8b 4c 24 ?? 85 db 74 ?? 48 3b cb 76 ?? 8b d3 48 8d 4c 24 ?? e8 ?? ?? ?? ?? 48 8b 4c 24 ?? 33 ed 8b dd 48 85 c9 74 ?? 8b b4 24 ?? ?? ?? ?? 66 66 0f 1f 84 00",
  ),
  (
    PatternId::AddString,
    1,
    "48 89 5c 24 10 48 89 74 24 18 57 48 83 ec 20 48 8b f1 48 8b da b9 20 00 00 00 e8 ?? ?? ?? ?? 48 89 44 24 30 0f 57 c0 48 8b f8 0f 11 00 48 c7 40 10 00 00 00 00 48 c7 40 18 0f 00 00 00 c6 00 00",
  ),
  (
    PatternId::StandardStringEntry,
    1,
    "40 53 56 57 41 56 48 83 ec ?? 80 3d ?? ?? ?? ?? ?? 49 8b d9 41 8b f0 48 63 fa 4c 8b f1 75 ?? ff 15 ?? ?? ?? ?? c6 05 ?? ?? ?? ?? ?? 4c 8b 13 4d 8b da 49 8b 42 ?? 44 0f b6 48 ?? 45 84 c9 75 ?? 48 8b c8 81 79 ?? ?? ?? ?? ?? 7d ?? 48 8b 49 ?? eb ??",
  ),
  (
    PatternId::UpperCaseString,
    1,
    "45 33 d2 4c 39 51 ?? 0f 86 ?? ?? ?? ?? 45 8b c2 4c 8d 1d ?? ?? ?? ?? 66 0f 1f 84 00 ?? ?? ?? ?? 48 8b 41 ?? 48 8b d1 48 83 f8 ?? 76 ?? 48 8b 11 41 80 3c 10 ?? 7c ?? 48 8b d1 48 83 f8 ?? 76 ?? 48 8b 11 41 80 3c 10 ?? 7f ?? 48 8b d1 48 83 f8 ?? 76 ?? 48 8b 11 41 80 04 10 ?? 48 8b c1 48 83 79 ?? ?? 76 ?? 48 8b 01 41 80 04 00 ?? 4c 8b 49 ?? 48 8b c1 49 83 f9 ?? 76 ?? 48 8b 01 41 0f be 04 00 83 c0 ?? 83 f8 ??",
  ),
  (
    PatternId::LowerCaseString,
    2,
    "45 33 d2 4c 39 51 ?? 0f 86 ?? ?? ?? ?? 45 8b c2 4c 8d 1d ?? ?? ?? ?? 66 0f 1f 84 00 ?? ?? ?? ?? 48 8b 41 ?? 48 8b d1 48 83 f8 ?? 76 ?? 48 8b 11 41 80 3c 10 ?? 7c ?? 48 8b d1 48 83 f8 ?? 76 ?? 48 8b 11 41 80 3c 10 ?? 7f ?? 48 8b d1 48 83 f8 ?? 76 ?? 48 8b 11 41 80 04 10 ?? 48 8b c1 48 83 79 ?? ?? 76 ?? 48 8b 01 41 80 04 00 ?? 4c 8b 49 ?? 48 8b c1 49 83 f9 ?? 76 ?? 48 8b 01 41 0f be 04 00 83 e8 ?? 83 f8 ??",
  ),
  (
    PatternId::CapitalizeStringWords,
    1,
    "48 89 5c 24 ?? 57 45 33 db b3 ?? 41 8b fb 48 39 79 ?? 0f 86 ?? ?? ?? ?? 48 89 74 24 ?? 45 8b c3 48 8d 35 ?? ?? ?? ?? 66 0f 1f 84 00 ?? ?? ?? ?? 48 8b 41 ?? 4c 8b c9 48 8b d0 48 83 f8 ?? 76 ?? 4c 8b 09 43 80 3c 08 ?? 75 ?? 41 ff c3 e9 ?? ?? ?? ?? 4c 8b c9 48 83 f8 ?? 76 ?? 4c 8b 09 43 80 3c 08 ?? 75 ?? 41 ff cb e9 ?? ?? ?? ?? 45 85 db 0f 8f ?? ?? ?? ?? 45 32 d2 84 db 0f 85 ?? ?? ?? ?? 4c 8b c9 48 83 f8 ?? 76 ?? 4c 8b 09 43 80 7c 08 ?? ?? 74 ?? 48 8b c1 48 83 fa ?? 76 ?? 48 8b 01 42 80 7c 00 ?? ?? 75 ??",
  ),
  (
    PatternId::CapitalizeStringFirstWord,
    1,
    "48 89 5c 24 ?? 48 89 6c 24 ?? 57 48 8b 69 ?? 33 db 40 b7 ?? 44 8b d3 48 85 ed 0f 84 ?? ?? ?? ?? 48 89 74 24 ?? 44 8b cb 48 8b 71 ?? 4c 89 74 24 ?? 4c 8d 35 ?? ?? ?? ?? 0f 1f 84 00 ?? ?? ?? ?? 45 32 db 48 8b c1 48 83 fe ?? 76 ?? 48 8b 01 41 80 3c 01 ?? 75 ?? ff c3 e9 ?? ?? ?? ?? 48 8b c1 4c 8b c6 48 83 fe ?? 76 ?? 48 8b 01 41 80 3c 01 ?? 75 ?? ff cb e9 ?? ?? ?? ?? 85 db 0f 8f ?? ?? ?? ?? 40 84 ff 75 ?? 48 8b c1 48 83 fe ?? 76 ?? 48 8b 01 41 80 7c 01 ?? ?? 74 ?? 48 8b c1 48 83 fe ?? 76 ?? 48 8b 01 42 80 7c 08 ?? ?? 75 ?? 41 b3 ?? 48 8b c1 48 8b d6 48 83 fe ?? 76 ?? 48 8b 01 42 80 7c 08 ?? ?? 75 ?? 45 85 d2 7e ?? 41 83 fa ?? 7c ?? 48 8b c1 48 83 fa ?? 76 ?? 48 8b 01 42 80 7c 08 ?? ?? 74 ?? 48 8b c1 48 83 fa ?? 76 ?? 48 8b 01 42 80 7c 08 ?? ?? 74 ?? 45 84 db 0f 84 ?? ?? ?? ?? 48 8b c1 49 83 f8 ?? 76 ?? 48 8b 01 41 80 3c 01 ?? 7c ?? 48 8b c1 49 83 f8 ?? 76 ?? 48 8b 01 42 80 3c 08 ?? 7e ?? 48 8b c1 49 83 f8 ?? 76 ?? 48 8b 01 41 0f be 04 01 83 c0 ?? 83 f8 ??",
  ),
];

pub fn search_patterns(bytes: &[u8], rva_base: usize) -> Result<OffsetsValues> {
  let matches = scan_patterns(bytes, rva_base, RAW_PATTERNS)?;

  let mut values = OffsetsValues::default();
  for (id, found) in matches {
    match id {
      PatternId::StringCopyN => values.string_copy_n = Some(found[0]),
      PatternId::StringAppendN => values.string_append_n = Some(found[0]),
      PatternId::StdStringCtor => values.std_string_ctor = Some(found[0]),
      PatternId::Addst => values.addst = Some(found[0]),
      PatternId::AddstTop => values.addst_top = Some(found[0]),
      PatternId::AddstFlag => values.addst_flag = Some(found[0]),
      PatternId::AddString => values.add_string = Some(found[0]),
      PatternId::StandardStringEntry => values.standardstringentry = Some(found[0]),
      PatternId::UpperCaseString => values.upper_case_string = Some(found[0]),
      PatternId::LowerCaseString => {
        values.simplify_string = Some(found[0]);
        values.lower_case_string = Some(found[1]);
      }
      PatternId::CapitalizeStringWords => values.capitalize_string_words = Some(found[0]),
      PatternId::CapitalizeStringFirstWord => values.capitalize_string_first_word = Some(found[0]),
    }
  }

  Ok(values)
}

fn read_pe64_text_section(path: &Path) -> Result<(usize, Vec<u8>)> {
  let mut file = std::fs::File::open(path)?;
  let file_len = file.metadata()?.len();
  let dos = read_file_range(&mut file, file_len, 0, 64, "DOS header")?;
  if &dos[0..2] != b"MZ" {
    return Err(anyhow!("{} is not a PE executable", path.display()));
  }

  let e_lfanew = read_u32_le(&dos, 0x3C) as u64;
  let pe_hdr = read_file_range(&mut file, file_len, e_lfanew, 26, "PE header")?;
  if &pe_hdr[0..4] != b"PE\0\0" || read_u16_le(&pe_hdr, 24) != 0x20b {
    return Err(anyhow!("{} is not a PE32+ executable", path.display()));
  }

  let num_sections = read_u16_le(&pe_hdr, 6) as usize;
  let opt_size = read_u16_le(&pe_hdr, 20) as u64;
  let section_table_off = e_lfanew
    .checked_add(24)
    .and_then(|v| v.checked_add(opt_size))
    .ok_or_else(|| anyhow!("PE section table offset overflow"))?;
  let section_table_size = num_sections.checked_mul(40).ok_or_else(|| anyhow!("PE section table size overflow"))?;
  let sections = read_file_range(
    &mut file,
    file_len,
    section_table_off,
    section_table_size,
    "PE section table",
  )?;

  for chunk in sections.chunks_exact(40) {
    let name_end = chunk[0..8].iter().position(|&b| b == 0).unwrap_or(8);
    if &chunk[0..name_end] == b".text" {
      let virtual_size = read_u32_le(chunk, 8) as usize;
      let virtual_address = read_u32_le(chunk, 12) as usize;
      let size_of_raw = read_u32_le(chunk, 16) as usize;
      let ptr_to_raw = read_u32_le(chunk, 20) as u64;
      let read_len = if virtual_size != 0 && virtual_size <= size_of_raw {
        virtual_size
      } else {
        size_of_raw
      };
      let text = read_file_range(&mut file, file_len, ptr_to_raw, read_len, ".text section")?;
      return Ok((virtual_address, text));
    }
  }

  Err(anyhow!(".text section not found in {}", path.display()))
}

pub fn find_win64_offsets_from_file(path: &Path) -> Result<OffsetsValues> {
  let (rva_base, bytes) = read_pe64_text_section(path)?;
  search_patterns(&bytes, rva_base)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::pattern::parse_pattern;
  use std::sync::atomic::{AtomicU64, Ordering};

  static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

  #[test]
  fn parse_pattern_handles_wildcards() {
    let parsed = parse_pattern("48 89 ?? 24").unwrap();
    assert_eq!(parsed, vec![Some(0x48), Some(0x89), None, Some(0x24)]);
  }

  #[test]
  fn search_patterns_finds_all_expected_offsets() {
    let mut buf = vec![0x90u8; 64];
    let mut cursor = 64usize;
    let mut expected_starts = Vec::new();

    for (id, expected_count, raw) in RAW_PATTERNS {
      let pat = parse_pattern(raw).unwrap();
      for _ in 0..*expected_count {
        let start = cursor;
        for (j, b) in pat.iter().enumerate() {
          buf.push(b.unwrap_or((j & 0xff) as u8));
        }
        buf.extend_from_slice(&[0xcc, 0xcc]);
        cursor = buf.len();
        expected_starts.push((*id, start));
      }
    }

    let rva_base = 0x1000;
    let result = search_patterns(&buf, rva_base).unwrap();

    for (id, start) in &expected_starts {
      let expected_rva = rva_base + start;
      match id {
        PatternId::StringCopyN => assert_eq!(result.string_copy_n, Some(expected_rva)),
        PatternId::StringAppendN => assert_eq!(result.string_append_n, Some(expected_rva)),
        PatternId::StdStringCtor => assert_eq!(result.std_string_ctor, Some(expected_rva)),
        PatternId::Addst => assert_eq!(result.addst, Some(expected_rva)),
        PatternId::AddstTop => assert_eq!(result.addst_top, Some(expected_rva)),
        PatternId::AddstFlag => assert_eq!(result.addst_flag, Some(expected_rva)),
        PatternId::AddString => assert_eq!(result.add_string, Some(expected_rva)),
        PatternId::StandardStringEntry => assert_eq!(result.standardstringentry, Some(expected_rva)),
        PatternId::UpperCaseString => assert_eq!(result.upper_case_string, Some(expected_rva)),
        PatternId::LowerCaseString => {
          assert!(result.simplify_string == Some(expected_rva) || result.lower_case_string == Some(expected_rva));
        }
        PatternId::CapitalizeStringWords => assert_eq!(result.capitalize_string_words, Some(expected_rva)),
        PatternId::CapitalizeStringFirstWord => {
          assert_eq!(result.capitalize_string_first_word, Some(expected_rva))
        }
      }
    }
    assert!(result.simplify_string < result.lower_case_string);
  }

  #[test]
  fn search_patterns_rejects_missing_or_duplicate_matches() {
    let empty_buf = vec![0x90u8; 256];
    assert!(search_patterns(&empty_buf, 0x1000).is_err());

    let mut dup_buf = vec![0x90u8; 64];
    for (id, expected_count, raw) in RAW_PATTERNS {
      let pat = parse_pattern(raw).unwrap();
      let copies = if *id == PatternId::StringCopyN {
        2
      } else {
        *expected_count
      };
      for _ in 0..copies {
        for (j, b) in pat.iter().enumerate() {
          dup_buf.push(b.unwrap_or((j & 0xff) as u8));
        }
        dup_buf.extend_from_slice(&[0xcc, 0xcc]);
      }
    }
    assert!(search_patterns(&dup_buf, 0x1000).is_err());
  }

  #[test]
  fn reads_pe64_text_section_from_disk() {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("dfint_pe_test_{}_{}.exe", std::process::id(), id));

    let e_lfanew = 0x80u32;
    let opt_size = 0xF0u16;
    let sec_off = e_lfanew as usize + 24 + opt_size as usize;
    let raw_off = 0x200u32;
    let text_bytes = b"\x90\x90\xc3\x90";

    let mut buf = vec![0u8; raw_off as usize + text_bytes.len()];
    buf[0..2].copy_from_slice(b"MZ");
    buf[0x3C..0x40].copy_from_slice(&e_lfanew.to_le_bytes());

    let pe = e_lfanew as usize;
    buf[pe..pe + 4].copy_from_slice(b"PE\0\0");
    buf[pe + 6..pe + 8].copy_from_slice(&1u16.to_le_bytes());
    buf[pe + 20..pe + 22].copy_from_slice(&opt_size.to_le_bytes());
    buf[pe + 24..pe + 26].copy_from_slice(&0x20bu16.to_le_bytes());

    buf[sec_off..sec_off + 5].copy_from_slice(b".text");
    buf[sec_off + 8..sec_off + 12].copy_from_slice(&(text_bytes.len() as u32).to_le_bytes());
    buf[sec_off + 12..sec_off + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    buf[sec_off + 16..sec_off + 20].copy_from_slice(&(text_bytes.len() as u32).to_le_bytes());
    buf[sec_off + 20..sec_off + 24].copy_from_slice(&raw_off.to_le_bytes());

    buf[raw_off as usize..].copy_from_slice(text_bytes);
    std::fs::write(&path, buf).unwrap();

    let (rva, data) = read_pe64_text_section(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(rva, 0x1000);
    assert_eq!(data, text_bytes);
  }
}
