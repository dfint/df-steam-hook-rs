use anyhow::Result;

use crate::config::{OffsetsValues, SymbolsValues};

#[cfg(target_os = "windows")]
fn find_win64_offsets() -> Result<OffsetsValues> {
  use anyhow::anyhow;
  use exe::{PtrPE, PE};

  let base = unsafe { winapi::um::libloaderapi::GetModuleHandleW(std::ptr::null()) as usize };
  if base == 0 {
    return Err(anyhow!("GetModuleHandleW returned null"));
  }
  let pe = unsafe { PtrPE::from_memory(base as *const u8)? };
  let text = pe.get_section_by_name(".text")?;
  let rva_base = text.virtual_address.0 as usize;
  let size = if text.virtual_size != 0 {
    text.virtual_size as usize
  } else {
    text.size_of_raw_data as usize
  };
  let bytes = unsafe { std::slice::from_raw_parts((base + rva_base) as *const u8, size) };
  dfint_offsets_search::pe::search_patterns(bytes, rva_base)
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
fn find_linux_symbols() -> Result<(OffsetsValues, SymbolsValues)> {
  let symbols = dfint_offsets_search::elf::default_linux_symbols();
  for (module, symbol) in dfint_offsets_search::elf::symbol_entries(&symbols)? {
    verify_linux_symbol(module, symbol)?;
  }

  let add_string = dfint_offsets_search::elf::find_linux_exe_offsets(std::path::Path::new("/proc/self/exe"))?;
  let offsets = OffsetsValues {
    utf_input: Some(0x38d),
    add_string: Some(add_string),
    ..Default::default()
  };

  Ok((offsets, symbols))
}

pub fn find_fallback_offsets() -> Result<(OffsetsValues, Option<SymbolsValues>)> {
  #[cfg(target_os = "windows")]
  {
    let offsets = find_win64_offsets()?;
    Ok((offsets, None))
  }
  #[cfg(target_os = "linux")]
  {
    let (offsets, symbols) = find_linux_symbols()?;
    Ok((offsets, Some(symbols)))
  }
}
