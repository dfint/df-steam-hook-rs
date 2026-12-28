use anyhow::Result;
use dlopen2::raw::Library;

use crate::config::{OffsetsValues, SymbolsValues};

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
    separate_string: Some(pair(
      "libg_src_lib.so",
      "_Z15separate_stringRKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEERSt6vectorIS4_SaIS4_EEi",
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
    symbols.separate_string.as_ref(),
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
