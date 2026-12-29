#[cfg(target_os = "linux")]
mod elf;
mod pattern;
#[cfg(any(target_os = "windows", test))]
mod pe;

use anyhow::Result;

use crate::config::{OffsetsValues, SymbolsValues};

pub fn find_fallback_offsets() -> Result<(OffsetsValues, Option<SymbolsValues>)> {
  #[cfg(target_os = "windows")]
  {
    let offsets = pe::find_win64_offsets()?;
    Ok((offsets, None))
  }
  #[cfg(target_os = "linux")]
  {
    let (offsets, symbols) = elf::find_linux_symbols()?;
    Ok((offsets, Some(symbols)))
  }
}
