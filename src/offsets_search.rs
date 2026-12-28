use anyhow::{anyhow, Result};

use crate::config::OffsetsValues;
#[cfg(target_os = "linux")]
use crate::config::SymbolsValues;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternId {
  StringCopyN,
  StringAppendN,
  StdStringCtor,
  Addst,
  AddstTop,
  AddstFlag,
  StandardStringEntry,
  UpperCaseString,
  LowerCaseString,
  CapitalizeStringWords,
  CapitalizeStringFirstWord,
}

struct PatternSpec {
  id: PatternId,
  expected_count: usize,
  pattern: Vec<Option<u8>>,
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

pub fn parse_pattern(spec: &str) -> Result<Vec<Option<u8>>> {
  spec
    .split_whitespace()
    .map(|tok| {
      if tok == "??" {
        Ok(None)
      } else {
        Ok(Some(u8::from_str_radix(tok, 16)?))
      }
    })
    .collect()
}

fn matches_pattern(slice: &[u8], pattern: &[Option<u8>]) -> bool {
  if slice.len() < pattern.len() {
    return false;
  }
  for (byte, expected) in slice.iter().zip(pattern.iter()) {
    if let Some(b) = expected {
      if byte != b {
        return false;
      }
    }
  }
  true
}

pub fn search_patterns(bytes: &[u8], rva_base: usize) -> Result<OffsetsValues> {
  let specs: Vec<PatternSpec> = RAW_PATTERNS
    .iter()
    .map(|(id, expected_count, raw)| {
      Ok(PatternSpec {
        id: *id,
        expected_count: *expected_count,
        pattern: parse_pattern(raw)?,
      })
    })
    .collect::<Result<Vec<_>>>()?;

  let mut by_first_byte: [Vec<usize>; 256] = std::array::from_fn(|_| Vec::new());
  for (idx, spec) in specs.iter().enumerate() {
    let first = spec
      .pattern
      .first()
      .and_then(|b| *b)
      .ok_or_else(|| anyhow!("pattern {:?} must start with a concrete byte", spec.id))?;
    by_first_byte[first as usize].push(idx);
  }

  let mut matches: Vec<Vec<usize>> = vec![Vec::new(); specs.len()];
  for (offset, &byte) in bytes.iter().enumerate() {
    for &spec_idx in &by_first_byte[byte as usize] {
      if matches_pattern(&bytes[offset..], &specs[spec_idx].pattern) {
        matches[spec_idx].push(rva_base + offset);
      }
    }
  }

  for (spec, found) in specs.iter().zip(matches.iter()) {
    if found.len() != spec.expected_count {
      return Err(anyhow!(
        "pattern {:?} matched {} times (expected {})",
        spec.id,
        found.len(),
        spec.expected_count
      ));
    }
  }

  let mut values = OffsetsValues::default();
  for (spec, found) in specs.iter().zip(matches.into_iter()) {
    match spec.id {
      PatternId::StringCopyN => values.string_copy_n = Some(found[0]),
      PatternId::StringAppendN => values.string_append_n = Some(found[0]),
      PatternId::StdStringCtor => values.std_string_ctor = Some(found[0]),
      PatternId::Addst => values.addst = Some(found[0]),
      PatternId::AddstTop => values.addst_top = Some(found[0]),
      PatternId::AddstFlag => values.addst_flag = Some(found[0]),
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

#[cfg(target_os = "windows")]
pub fn find_win64_offsets() -> Result<OffsetsValues> {
  use exe::{PtrPE, PE};

  let base = *crate::utils::MODULE;
  let pe = unsafe { PtrPE::from_memory(base as *const u8)? };
  let text = pe.get_section_by_name(".text")?;
  let rva_base = text.virtual_address.0 as usize;
  let size = if text.virtual_size != 0 {
    text.virtual_size as usize
  } else {
    text.size_of_raw_data as usize
  };
  let bytes = unsafe { std::slice::from_raw_parts((base + rva_base) as *const u8, size) };
  search_patterns(bytes, rva_base)
}

#[cfg(target_os = "linux")]
fn verify_linux_symbol(module: &str, symbol: &str) -> Result<()> {
  use dlopen2::raw::Library;

  let lib = if module == "self" {
    Library::open_self()?
  } else {
    Library::open(module)?
  };
  let _addr: *const () = unsafe { lib.symbol(symbol)? };
  Ok(())
}

#[cfg(target_os = "linux")]
pub fn find_linux_symbols() -> Result<(OffsetsValues, SymbolsValues)> {
  let pair = |module: &str, symbol: &str| vec![String::from(module), String::from(symbol)];
  let symbols = SymbolsValues {
    enabler: Some(pair("self", "enabler")),
    std_string_append: Some(pair(
      "self",
      "_ZNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEE6appendEPKc",
    )),
    std_string_assign: Some(pair(
      "self",
      "_ZNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEE6assignEPKc",
    )),
    addst: Some(pair(
      "libg_src_lib.so",
      "_ZN9graphicst5addstERKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE13justificationi",
    )),
    addst_top: Some(pair(
      "libg_src_lib.so",
      "_ZN9graphicst9top_addstERKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE13justificationi",
    )),
    addst_flag: Some(pair(
      "libg_src_lib.so",
      "_ZN9graphicst10addst_flagERKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE13justificationij",
    )),
    standardstringentry: Some(pair(
      "libg_src_lib.so",
      "_Z19standardstringentryRNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEEijRSt3setIlSt4lessIlESaIlEEPKc",
    )),
    simplify_string: Some(pair(
      "libg_src_lib.so",
      "_Z15simplify_stringRNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE",
    )),
    upper_case_string: Some(pair(
      "libg_src_lib.so",
      "_Z17upper_case_stringRNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE",
    )),
    lower_case_string: Some(pair(
      "libg_src_lib.so",
      "_Z17lower_case_stringRNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE",
    )),
    capitalize_string_words: Some(pair(
      "libg_src_lib.so",
      "_Z23capitalize_string_wordsRNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE",
    )),
    capitalize_string_first_word: Some(pair(
      "libg_src_lib.so",
      "_Z28capitalize_string_first_wordRNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE",
    )),
  };

  for entry in [
    symbols.enabler.as_ref(),
    symbols.std_string_append.as_ref(),
    symbols.std_string_assign.as_ref(),
    symbols.addst.as_ref(),
    symbols.addst_top.as_ref(),
    symbols.addst_flag.as_ref(),
    symbols.standardstringentry.as_ref(),
    symbols.simplify_string.as_ref(),
    symbols.upper_case_string.as_ref(),
    symbols.lower_case_string.as_ref(),
    symbols.capitalize_string_words.as_ref(),
    symbols.capitalize_string_first_word.as_ref(),
  ]
  .into_iter()
  .flatten()
  {
    verify_linux_symbol(&entry[0], &entry[1])?;
  }

  let offsets = OffsetsValues {
    utf_input: Some(0x38d),
    ..Default::default()
  };

  Ok((offsets, symbols))
}

#[cfg(test)]
mod tests {
  use super::*;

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
    let buf = vec![0x90u8; 256];
    assert!(search_patterns(&buf, 0x1000).is_err());
  }
}
