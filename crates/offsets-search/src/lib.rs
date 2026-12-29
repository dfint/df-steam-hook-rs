pub mod elf;
pub mod pattern;
pub mod pe;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct OffsetsValues {
  pub string_copy_n: Option<usize>,
  pub string_append_n: Option<usize>,
  pub std_string_ctor: Option<usize>,
  pub addst: Option<usize>,
  pub addst_top: Option<usize>,
  pub addst_flag: Option<usize>,
  pub add_string: Option<usize>,
  pub standardstringentry: Option<usize>,
  pub simplify_string: Option<usize>,
  pub upper_case_string: Option<usize>,
  pub lower_case_string: Option<usize>,
  pub capitalize_string_words: Option<usize>,
  pub capitalize_string_first_word: Option<usize>,
  pub utf_input: Option<usize>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize)]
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

pub(crate) fn read_file_range(
  file: &mut File,
  file_len: u64,
  offset: u64,
  size: usize,
  label: &str,
) -> Result<Vec<u8>> {
  let size_u64 = u64::try_from(size).map_err(|_| anyhow!("{label} size overflows u64"))?;
  let end = offset.checked_add(size_u64).ok_or_else(|| anyhow!("{label} range overflows u64"))?;
  if end > file_len {
    return Err(anyhow!("{label} range {offset}..{end} exceeds file length {file_len}"));
  }
  let mut buf = Vec::new();
  buf.try_reserve_exact(size).map_err(|err| anyhow!("failed to allocate {size} bytes for {label}: {err}"))?;
  buf.resize(size, 0);
  file.seek(SeekFrom::Start(offset))?;
  file.read_exact(&mut buf)?;
  Ok(buf)
}

pub(crate) fn read_u16_le(buf: &[u8], offset: usize) -> u16 {
  u16::from_le_bytes([buf[offset], buf[offset + 1]])
}

pub(crate) fn read_u32_le(buf: &[u8], offset: usize) -> u32 {
  u32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]])
}

pub(crate) fn read_u64_le(buf: &[u8], offset: usize) -> u64 {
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
