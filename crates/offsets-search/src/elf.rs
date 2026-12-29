use anyhow::{anyhow, Result};
use std::path::Path;

use crate::pattern::scan_patterns;
use crate::{read_file_range, read_u16_le, read_u32_le, read_u64_le, OffsetsValues, SymbolsValues};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElfPatternId {
  AddString,
}

const ELF_RAW_PATTERNS: &[(ElfPatternId, usize, &str)] = &[(
  ElfPatternId::AddString,
  1,
  "f3 0f 1e fa 41 57 41 56 49 89 fe bf 20 00 00 00 41 55 41 54 55 48 89 f5 53 48 83 ec 28 64 48 8b 04 25 28 00 00 00 48 89 44 24 18 31 c0 e8 ?? ?? ?? ?? 4c 8d 68 10 48 c7 40 08 00 00 00 00 48 89 c3 4c 89 28 c6 40 10 00",
)];

pub fn default_linux_symbols() -> SymbolsValues {
  let pair = |module: &str, symbol: &str| vec![String::from(module), String::from(symbol)];
  SymbolsValues {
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
  }
}

pub fn symbol_entries(symbols: &SymbolsValues) -> Result<Vec<(&str, &str)>> {
  [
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
  .map(|entry| match entry.as_slice() {
    [module, symbol, ..] => Ok((module.as_str(), symbol.as_str())),
    _ => Err(anyhow!("symbol entry must contain [module, symbol]")),
  })
  .collect()
}

fn read_elf64_section(path: &Path, section_name: &[u8]) -> Result<(usize, Vec<u8>)> {
  let mut file = std::fs::File::open(path)?;
  let file_len = file.metadata()?.len();
  let ehdr = read_file_range(&mut file, file_len, 0, 64, "ELF64 header")?;

  if &ehdr[0..4] != b"\x7fELF" || ehdr[4] != 2 || ehdr[5] != 1 {
    return Err(anyhow!("{} is not a little-endian ELF64 binary", path.display()));
  }

  let e_shoff = read_u64_le(&ehdr, 40);
  let e_shentsize = read_u16_le(&ehdr, 58) as usize;
  let e_shnum = read_u16_le(&ehdr, 60) as usize;
  let e_shstrndx = read_u16_le(&ehdr, 62) as usize;

  if e_shentsize < 64 || e_shnum == 0 || e_shstrndx >= e_shnum {
    return Err(anyhow!("invalid ELF64 section table in {}", path.display()));
  }

  let sh_table_size = e_shentsize.checked_mul(e_shnum).ok_or_else(|| anyhow!("ELF64 section table size overflow"))?;
  let sh_table = read_file_range(&mut file, file_len, e_shoff, sh_table_size, "ELF64 section table")?;

  let shstr_hdr = &sh_table[e_shstrndx * e_shentsize..];
  let shstr_off = read_u64_le(shstr_hdr, 24);
  let shstr_size =
    usize::try_from(read_u64_le(shstr_hdr, 32)).map_err(|_| anyhow!("ELF64 .shstrtab size overflows usize"))?;
  let shstrtab = read_file_range(&mut file, file_len, shstr_off, shstr_size, "ELF64 .shstrtab")?;

  for idx in 0..e_shnum {
    let shdr = &sh_table[idx * e_shentsize..];
    let sh_name = read_u32_le(shdr, 0) as usize;
    if sh_name >= shstrtab.len() {
      continue;
    }
    let name_end = shstrtab[sh_name..].iter().position(|&b| b == 0).map(|pos| sh_name + pos).unwrap_or(shstrtab.len());
    if &shstrtab[sh_name..name_end] == section_name {
      let sh_addr =
        usize::try_from(read_u64_le(shdr, 16)).map_err(|_| anyhow!("ELF64 section address overflows usize"))?;
      let sh_offset = read_u64_le(shdr, 24);
      let sh_size =
        usize::try_from(read_u64_le(shdr, 32)).map_err(|_| anyhow!("ELF64 section size overflows usize"))?;
      let data = read_file_range(
        &mut file,
        file_len,
        sh_offset,
        sh_size,
        &String::from_utf8_lossy(section_name),
      )?;
      return Ok((sh_addr, data));
    }
  }

  Err(anyhow!(
    "{} section not found in {}",
    String::from_utf8_lossy(section_name),
    path.display()
  ))
}

pub fn find_linux_exe_offsets(exe_path: &Path) -> Result<usize> {
  let (text_va, text_bytes) = read_elf64_section(exe_path, b".text")?;
  let matches = scan_patterns(&text_bytes, text_va, ELF_RAW_PATTERNS)?;
  Ok(matches[0].1[0])
}

pub fn verify_elf_symbol_in_file(path: &Path, symbol: &str) -> Result<()> {
  let (_, dynsym) = read_elf64_section(path, b".dynsym")?;
  let (_, dynstr) = read_elf64_section(path, b".dynstr")?;

  for sym in dynsym.chunks_exact(24) {
    let st_name = read_u32_le(sym, 0) as usize;
    if st_name >= dynstr.len() {
      continue;
    }
    let end = dynstr[st_name..].iter().position(|&b| b == 0).map(|pos| st_name + pos).unwrap_or(dynstr.len());
    if &dynstr[st_name..end] == symbol.as_bytes() {
      return Ok(());
    }
  }

  Err(anyhow!("symbol '{}' not found in {}", symbol, path.display()))
}

pub fn find_linux_offsets_from_file(exe_path: &Path) -> Result<(OffsetsValues, SymbolsValues)> {
  let symbols = default_linux_symbols();
  let exe_dir = exe_path.parent().ok_or_else(|| anyhow!("{} has no parent directory", exe_path.display()))?;

  for (module, symbol) in symbol_entries(&symbols)? {
    let target = if module == "self" {
      exe_path.to_path_buf()
    } else {
      exe_dir.join(module)
    };
    verify_elf_symbol_in_file(&target, symbol)?;
  }

  let add_string = find_linux_exe_offsets(exe_path)?;
  let offsets = OffsetsValues {
    utf_input: Some(0x38d),
    add_string: Some(add_string),
    ..Default::default()
  };

  Ok((offsets, symbols))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::pattern::parse_pattern;
  use std::sync::atomic::{AtomicU64, Ordering};

  static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

  fn write_minimal_elf64(path: &Path, text_va: u64, text_bytes: &[u8]) {
    let shstrtab = b"\0.text\0.shstrtab\0";
    let text_off = 64u64;
    let shstr_off = text_off + text_bytes.len() as u64;
    let shoff = shstr_off + shstrtab.len() as u64;

    let mut buf = vec![0u8; shoff as usize + 3 * 64];
    buf[0..4].copy_from_slice(b"\x7fELF");
    buf[4] = 2;
    buf[5] = 1;
    buf[6] = 1;
    buf[16..18].copy_from_slice(&2u16.to_le_bytes());
    buf[18..20].copy_from_slice(&62u16.to_le_bytes());
    buf[40..48].copy_from_slice(&shoff.to_le_bytes());
    buf[58..60].copy_from_slice(&64u16.to_le_bytes());
    buf[60..62].copy_from_slice(&3u16.to_le_bytes());
    buf[62..64].copy_from_slice(&2u16.to_le_bytes());

    buf[text_off as usize..shstr_off as usize].copy_from_slice(text_bytes);
    buf[shstr_off as usize..shoff as usize].copy_from_slice(shstrtab);

    let s1 = shoff as usize + 64;
    buf[s1..s1 + 4].copy_from_slice(&1u32.to_le_bytes());
    buf[s1 + 4..s1 + 8].copy_from_slice(&1u32.to_le_bytes());
    buf[s1 + 16..s1 + 24].copy_from_slice(&text_va.to_le_bytes());
    buf[s1 + 24..s1 + 32].copy_from_slice(&text_off.to_le_bytes());
    buf[s1 + 32..s1 + 40].copy_from_slice(&(text_bytes.len() as u64).to_le_bytes());

    let s2 = shoff as usize + 128;
    buf[s2..s2 + 4].copy_from_slice(&7u32.to_le_bytes());
    buf[s2 + 4..s2 + 8].copy_from_slice(&3u32.to_le_bytes());
    buf[s2 + 24..s2 + 32].copy_from_slice(&shstr_off.to_le_bytes());
    buf[s2 + 32..s2 + 40].copy_from_slice(&(shstrtab.len() as u64).to_le_bytes());

    std::fs::write(path, buf).unwrap();
  }

  #[test]
  fn finds_elf_patterns_in_elf64_text_section() {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("dfint_elf_test_{}_{}.bin", std::process::id(), id));

    let mut text = vec![0x90u8; 32];
    let mut expected = Vec::new();
    for (id, _, raw) in ELF_RAW_PATTERNS {
      expected.push((*id, 0x401000 + text.len()));
      for b in parse_pattern(raw).unwrap() {
        text.push(b.unwrap_or(0));
      }
      text.extend_from_slice(&[0xc3, 0x90]);
    }

    write_minimal_elf64(&path, 0x401000, &text);
    let add_string = find_linux_exe_offsets(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(add_string, expected[0].1);
  }
}
