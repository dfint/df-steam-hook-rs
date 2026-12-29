use anyhow::{anyhow, Result};
use dlopen2::raw::Library;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use super::pattern::scan_patterns;
use crate::config::{OffsetsValues, SymbolsValues};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElfPatternId {
  WordWrap,
  AddString,
}

const ELF_RAW_PATTERNS: &[(ElfPatternId, usize, &str)] = &[
  (
    ElfPatternId::WordWrap,
    1,
    "f3 0f 1e fa 41 57 41 56 41 55 41 54 55 48 89 fd 53 48 81 ec 68 0d 00 00 48 8b 56 08 64 48 8b 04 25 28 00 00 00",
  ),
  (
    ElfPatternId::AddString,
    1,
    "f3 0f 1e fa 41 57 41 56 49 89 fe bf 20 00 00 00 41 55 41 54 55 48 89 f5 53 48 83 ec 28 64 48 8b 04 25 28 00 00 00 48 89 44 24 18 31 c0 e8 ?? ?? ?? ?? 4c 8d 68 10 48 c7 40 08 00 00 00 00 48 89 c3 4c 89 28 c6 40 10 00",
  ),
];

fn read_u16_le(buf: &[u8], offset: usize) -> u16 {
  u16::from_le_bytes([buf[offset], buf[offset + 1]])
}

fn read_u32_le(buf: &[u8], offset: usize) -> u32 {
  u32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]])
}

fn read_u64_le(buf: &[u8], offset: usize) -> u64 {
  u64::from_le_bytes([
    buf[offset],
    buf[offset + 1],
    buf[offset + 2],
    buf[offset + 3],
    buf[offset + 4],
    buf[offset + 5],
    buf[offset + 6],
    buf[offset + 7],
  ])
}

fn read_elf64_text_section(path: &Path) -> Result<(usize, Vec<u8>)> {
  let mut file = std::fs::File::open(path)?;
  let mut ehdr = [0u8; 64];
  file.read_exact(&mut ehdr)?;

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
  let mut sh_table = vec![0u8; sh_table_size];
  file.seek(SeekFrom::Start(e_shoff))?;
  file.read_exact(&mut sh_table)?;

  let shstr_hdr = &sh_table[e_shstrndx * e_shentsize..];
  let shstr_off = read_u64_le(shstr_hdr, 24);
  let shstr_size = read_u64_le(shstr_hdr, 32) as usize;
  let mut shstrtab = vec![0u8; shstr_size];
  file.seek(SeekFrom::Start(shstr_off))?;
  file.read_exact(&mut shstrtab)?;

  for idx in 0..e_shnum {
    let shdr = &sh_table[idx * e_shentsize..];
    let sh_name = read_u32_le(shdr, 0) as usize;
    if sh_name >= shstrtab.len() {
      continue;
    }
    let name_end = shstrtab[sh_name..].iter().position(|&b| b == 0).map(|pos| sh_name + pos).unwrap_or(shstrtab.len());
    if &shstrtab[sh_name..name_end] == b".text" {
      let sh_addr = read_u64_le(shdr, 16) as usize;
      let sh_offset = read_u64_le(shdr, 24);
      let sh_size = read_u64_le(shdr, 32) as usize;
      let mut text = vec![0u8; sh_size];
      file.seek(SeekFrom::Start(sh_offset))?;
      file.read_exact(&mut text)?;
      return Ok((sh_addr, text));
    }
  }

  Err(anyhow!(".text section not found in {}", path.display()))
}

fn find_linux_exe_offsets(exe_path: &Path) -> Result<(usize, usize)> {
  let (text_va, text_bytes) = read_elf64_text_section(exe_path)?;
  let matches = scan_patterns(&text_bytes, text_va, ELF_RAW_PATTERNS)?;
  let mut word_wrap = None;
  let mut add_string = None;
  for (id, found) in matches {
    match id {
      ElfPatternId::WordWrap => word_wrap = Some(found[0]),
      ElfPatternId::AddString => add_string = Some(found[0]),
    }
  }
  Ok((
    word_wrap.ok_or_else(|| anyhow!("missing word_wrap match"))?,
    add_string.ok_or_else(|| anyhow!("missing add_string match"))?,
  ))
}

fn verify_linux_symbol(module: &str, symbol: &str) -> Result<()> {
  let lib = if module == "self" {
    Library::open_self()?
  } else {
    Library::open(module)?
  };
  let _addr: *const () = unsafe { lib.symbol(symbol)? };
  Ok(())
}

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
    add_paragraph: Some(pair(
      "libg_src_lib.so",
      "_ZN17curses_text_boxst13add_paragraphERKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEEi",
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
    symbols.add_paragraph.as_ref(),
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

  let (word_wrap, add_string) = find_linux_exe_offsets(Path::new("/proc/self/exe"))?;

  let offsets = OffsetsValues {
    utf_input: Some(0x38d),
    word_wrap: Some(word_wrap),
    add_string: Some(add_string),
    ..Default::default()
  };

  Ok((offsets, symbols))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::offsets_search::pattern::parse_pattern;
  use std::sync::atomic::{AtomicU64, Ordering};

  static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

  fn write_minimal_elf64(path: &Path, text_va: u64, text_bytes: &[u8]) {
    let shstrtab = b"\0.text\0.shstrtab\0";
    let text_off = 64u64;
    let shstr_off = text_off + text_bytes.len() as u64;
    let shoff = shstr_off + shstrtab.len() as u64;

    let mut buf = vec![0u8; shoff as usize + 3 * 64];
    buf[0..4].copy_from_slice(b"\x7fELF");
    buf[4] = 2; // ELFCLASS64
    buf[5] = 1; // ELFDATA2LSB
    buf[6] = 1; // EV_CURRENT
    buf[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    buf[18..20].copy_from_slice(&62u16.to_le_bytes()); // EM_X86_64
    buf[40..48].copy_from_slice(&shoff.to_le_bytes());
    buf[58..60].copy_from_slice(&64u16.to_le_bytes());
    buf[60..62].copy_from_slice(&3u16.to_le_bytes());
    buf[62..64].copy_from_slice(&2u16.to_le_bytes());

    buf[text_off as usize..shstr_off as usize].copy_from_slice(text_bytes);
    buf[shstr_off as usize..shoff as usize].copy_from_slice(shstrtab);

    // Section 1: .text
    let s1 = shoff as usize + 64;
    buf[s1..s1 + 4].copy_from_slice(&1u32.to_le_bytes()); // sh_name = ".text"
    buf[s1 + 4..s1 + 8].copy_from_slice(&1u32.to_le_bytes()); // SHT_PROGBITS
    buf[s1 + 16..s1 + 24].copy_from_slice(&text_va.to_le_bytes());
    buf[s1 + 24..s1 + 32].copy_from_slice(&text_off.to_le_bytes());
    buf[s1 + 32..s1 + 40].copy_from_slice(&(text_bytes.len() as u64).to_le_bytes());

    // Section 2: .shstrtab
    let s2 = shoff as usize + 128;
    buf[s2..s2 + 4].copy_from_slice(&7u32.to_le_bytes()); // sh_name = ".shstrtab"
    buf[s2 + 4..s2 + 8].copy_from_slice(&3u32.to_le_bytes()); // SHT_STRTAB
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
    let (word_wrap, add_string) = find_linux_exe_offsets(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(word_wrap, expected[0].1);
    assert_eq!(add_string, expected[1].1);
  }
}
