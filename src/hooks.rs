use anyhow::Result;
use retour::static_detour;
use std::cell::Cell;
use std::ffi::c_char;

use crate::config::CONFIG;
use crate::cxxstring::CxxString;
use crate::dictionary::DICTIONARY;
use crate::utils;

use r#macro::hook;

thread_local! {
  static SKIP_NESTED_TRANSLATION: Cell<bool> = const { Cell::new(false) };
}

struct NestedTranslationGuard(bool);

impl NestedTranslationGuard {
  fn enter() -> Self {
    let prev = SKIP_NESTED_TRANSLATION.with(|flag| flag.replace(true));
    Self(prev)
  }
}

impl Drop for NestedTranslationGuard {
  fn drop(&mut self) {
    SKIP_NESTED_TRANSLATION.with(|flag| flag.set(self.0));
  }
}

fn should_skip_nested_translation() -> bool {
  SKIP_NESTED_TRANSLATION.with(Cell::get)
}

unsafe fn with_translated_cxxstring(hook_name: &str, src: *const u8, f: impl FnOnce(*const u8)) {
  let s = CxxString::from_ptr(src);
  let raw = s.to_bytes_without_nul();
  if let Some(translate) = DICTIONARY.get(raw) {
    log::info!("{hook_name} hit: {:?}", String::from_utf8_lossy(raw));
    let _guard = NestedTranslationGuard::enter();
    let mut buf = Vec::with_capacity(translate.len().max(16));
    buf.extend_from_slice(translate);
    buf.resize(buf.len().max(16), 0);
    let len = translate.len().saturating_sub(1);
    let mut cxxstr = CxxString::new(buf.as_mut_ptr(), len);
    #[cfg(target_os = "linux")]
    {
      if cxxstr.len < 16 {
        cxxstr.ptr = cxxstr.sso.buf.as_mut_ptr();
      }
    }
    f(cxxstr.as_ptr());
  } else {
    log::info!("{hook_name} miss: {:?}", String::from_utf8_lossy(raw));
    f(src);
  }
}

#[cfg(target_os = "linux")]
#[static_init::dynamic]
static ENABLER: usize = unsafe {
  match CONFIG.symbol.is_some() {
    true => {
      utils::symbol_handle_self::<*const i64>(&CONFIG.symbol.as_ref().unwrap().enabler.as_ref().unwrap()[1]) as usize
    }
    false => 0 as usize,
  }
};

pub unsafe fn attach_all() -> Result<()> {
  if CONFIG.settings.enable_translation {
    attach_string_copy_n()?;
    attach_string_append_n()?;
    attach_std_string_ctor()?;
    attach_std_string_append()?;
    attach_std_string_assign()?;
    attach_addst()?;
    attach_addst_top()?;
    attach_addst_flag()?;
    attach_add_paragraph()?;
    attach_word_wrap()?;
    attach_add_string()?;
  }
  if CONFIG.settings.enable_search && CONFIG.encoding.parsed {
    attach_standardstringentry()?;
    attach_simplify_string()?;
    attach_upper_case_string()?;
    attach_lower_case_string()?;
    attach_capitalize_string_words()?;
    attach_capitalize_string_first_word()?;
  }
  Ok(())
}

pub unsafe fn enable_translation() -> Result<()> {
  enable_string_copy_n()?;
  enable_string_append_n()?;
  enable_std_string_ctor()?;
  enable_std_string_append()?;
  enable_std_string_assign()?;
  enable_addst()?;
  enable_addst_top()?;
  enable_addst_flag()?;
  enable_add_paragraph()?;
  enable_word_wrap()?;
  enable_add_string()?;
  Ok(())
}

pub unsafe fn enable_search() -> Result<()> {
  enable_standardstringentry()?;
  enable_simplify_string()?;
  enable_upper_case_string()?;
  enable_lower_case_string()?;
  enable_capitalize_string_words()?;
  enable_capitalize_string_first_word()?;
  Ok(())
}

pub unsafe fn enable_all() -> Result<()> {
  enable_translation()?;
  enable_search()?;
  Ok(())
}

pub unsafe fn disable_translation() -> Result<()> {
  disable_string_copy_n()?;
  disable_string_append_n()?;
  disable_std_string_ctor()?;
  disable_std_string_append()?;
  disable_std_string_assign()?;
  disable_addst()?;
  disable_addst_top()?;
  disable_addst_flag()?;
  disable_add_paragraph()?;
  disable_word_wrap()?;
  disable_add_string()?;
  Ok(())
}

pub unsafe fn disable_search() -> Result<()> {
  disable_standardstringentry()?;
  disable_simplify_string()?;
  disable_upper_case_string()?;
  disable_lower_case_string()?;
  disable_capitalize_string_words()?;
  disable_capitalize_string_first_word()?;
  Ok(())
}

pub unsafe fn disable_all() -> Result<()> {
  disable_translation()?;
  disable_search()?;
  Ok(())
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(bypass))]
fn string_copy_n(dst: *mut c_char, src: *const u8, size: usize) -> *mut c_char {
  unsafe {
    if should_skip_nested_translation() {
      return original!(dst, src, size);
    }
    match (std::slice::from_raw_parts(src, size), size > 1) {
      (value, true) => match DICTIONARY.get(value) {
        Some(translate) => {
          let (ptr, len, _) = translate.to_owned().into_raw_parts();
          original!(dst, ptr, len - 1)
        }
        _ => original!(dst, src, size),
      },
      (_, _) => original!(dst, src, size),
    }
  }
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(bypass))]
fn string_append_n(dst: *mut c_char, src: *const u8, size: usize) -> *mut c_char {
  unsafe {
    if should_skip_nested_translation() {
      return original!(dst, src, size);
    }
    match (std::slice::from_raw_parts(src, size), size > 1) {
      (value, true) => match DICTIONARY.get(value) {
        Some(translate) => {
          let (ptr, len, _) = translate.to_owned().into_raw_parts();
          original!(dst, ptr, len - 1)
        }
        _ => original!(dst, src, size),
      },
      (_, _) => original!(dst, src, size),
    }
  }
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(bypass))]
fn std_string_ctor(dst: *const u8, src: *const u8, size: usize) -> *const u8 {
  unsafe {
    if should_skip_nested_translation() {
      return original!(dst, src, size);
    }
    match (std::slice::from_raw_parts(src, size), size > 1) {
      (value, true) => match DICTIONARY.get(value) {
        Some(translate) => {
          let (ptr, len, _) = translate.to_owned().into_raw_parts();
          original!(dst, ptr, len - 1)
        }
        _ => original!(dst, src, size),
      },
      (_, _) => original!(dst, src, size),
    }
  }
}

#[cfg_attr(target_os = "windows", hook(bypass))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn std_string_append(dst: *const u8, src: *const u8) -> *const u8 {
  unsafe {
    if should_skip_nested_translation() {
      return original!(dst, src);
    }
    match std::ffi::CStr::from_ptr(src as *const c_char).to_bytes() {
      (value) => match DICTIONARY.get(value) {
        Some(translate) => {
          let (ptr, _, _) = translate.to_owned().into_raw_parts();
          original!(dst, ptr)
        }
        _ => original!(dst, src),
      },
      _ => original!(dst, src),
    }
  }
}

#[cfg_attr(target_os = "windows", hook(bypass))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn std_string_assign(dst: *const u8, src: *const u8) -> *const u8 {
  unsafe {
    if should_skip_nested_translation() {
      return original!(dst, src);
    }
    match std::ffi::CStr::from_ptr(src as *const c_char).to_bytes() {
      (value) => match DICTIONARY.get(value) {
        Some(translate) => {
          let (ptr, _, _) = translate.to_owned().into_raw_parts();
          original!(dst, ptr)
        }
        _ => original!(dst, src),
      },
      _ => original!(dst, src),
    }
  }
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn addst(gps: usize, src: *const u8, justify: u8, space: u32) {
  unsafe {
    let s = CxxString::from_ptr(src);
    match s.to_bytes_without_nul() {
      converted => match DICTIONARY.get(converted) {
        Some(translate) => {
          let (ptr, len, _) = translate.to_owned().into_raw_parts();
          let mut cxxstr = CxxString::new(ptr, len - 1);
          #[cfg(target_os = "linux")]
          {
            if cxxstr.len < 16 {
              cxxstr.ptr = cxxstr.sso.buf.as_mut_ptr();
            }
          }
          original!(gps, cxxstr.as_ptr(), justify, space)
        }
        _ => original!(gps, src, justify, space),
      },
      _ => original!(gps, src, justify, space),
    }
  }
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn addst_top(gps: usize, src: *const u8, justify: u8, space: u32) {
  unsafe {
    let s = CxxString::from_ptr(src);
    match s.to_bytes_without_nul() {
      converted => match DICTIONARY.get(converted) {
        Some(translate) => {
          let (ptr, len, _) = translate.to_owned().into_raw_parts();
          let mut cxxstr = CxxString::new(ptr, len - 1);
          #[cfg(target_os = "linux")]
          {
            if cxxstr.len < 16 {
              cxxstr.ptr = cxxstr.sso.buf.as_mut_ptr();
            }
          }
          original!(gps, cxxstr.as_ptr(), justify, space)
        }
        _ => original!(gps, src, justify, space),
      },
      _ => original!(gps, src, justify, space),
    }
  }
}

#[cfg_attr(target_os = "windows", hook(bypass))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn addst_flag(gps: usize, src: *const u8, a3: usize, a4: usize, flag: u32) {
  unsafe {
    let s = CxxString::from_ptr(src);
    match s.to_bytes_without_nul() {
      converted => match DICTIONARY.get(converted) {
        Some(translate) => {
          let (ptr, len, _) = translate.to_owned().into_raw_parts();
          let mut cxxstr = CxxString::new(ptr, len - 1);
          #[cfg(target_os = "linux")]
          {
            if cxxstr.len < 16 {
              cxxstr.ptr = cxxstr.sso.buf.as_mut_ptr();
            }
          }
          original!(gps, cxxstr.as_ptr(), a3, a4, flag)
        }
        _ => original!(gps, src, a3, a4, flag),
      },
      _ => original!(gps, src, a3, a4, flag),
    }
  }
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn add_paragraph(text_box: usize, src: *const u8, para_width: i32) {
  unsafe {
    with_translated_cxxstring("add_paragraph", src, |translated| {
      original!(text_box, translated, para_width)
    });
  }
}

#[hook(by_offset)]
fn word_wrap(text_box: usize, src: *const u8) {
  unsafe {
    with_translated_cxxstring("word_wrap", src, |translated| original!(text_box, translated));
  }
}

#[hook(by_offset)]
fn add_string(vec: usize, src: *const u8) {
  unsafe {
    with_translated_cxxstring("add_string", src, |translated| original!(vec, translated));
  }
}

#[non_exhaustive]
struct StringEntry;

#[allow(dead_code)]
impl StringEntry {
  pub const LETTERS: u8 = 1;
  pub const SPACE: u8 = 2;
  pub const NUMBERS: u8 = 4;
  pub const CAPS: u8 = 8;
  pub const SYMBOLS: u8 = 16;
  pub const STRINGENTRY_FILENAME: u8 = 32;
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn standardstringentry(src: *const u8, maxlen: usize, flag: u8, events_ptr: *const u8, utf: *const u32) -> bool {
  unsafe {
    let utf_a = std::slice::from_raw_parts_mut(utf as *mut u32, 8);
    #[cfg(target_os = "linux")]
    {
      let utf_a = std::slice::from_raw_parts_mut(
        (*ENABLER + &CONFIG.offset.as_ref().unwrap().utf_input.unwrap()) as *mut u32,
        8,
      );
    }

    let content = CxxString::from_ptr(src);
    let mut any_valid = false;

    for i in 0..8 {
      if utf_a[i] == 0 || utf_a[i] == 10 || content.size() >= maxlen {
        break;
      }

      if utf_a[i] > 122 && CONFIG.encoding.utf.contains_key(&utf_a[i]) {
        let entry = CONFIG.encoding.utf[&utf_a[i]];
        utf_a[i] = match (flag & StringEntry::CAPS) > 0 {
          true => capitalize(entry),
          false => entry,
        } as u32;

        if content.size() < maxlen {
          content.push_back(utf_a[i] as u8);
          any_valid = true;
        }
      }
    }

    // Always call original! so DF runs its housekeeping (notably `events.clear()`),
    // passing an empty text-input buffer when we already consumed non-ASCII input to
    // prevent DF from inserting duplicate characters when `STRINGENTRY_SYMBOLS` is set.
    let empty_utf = [0u32; 8];
    let utf_ptr = if any_valid { empty_utf.as_ptr() } else { utf_a.as_ptr() };
    let orig_res = original!(content.as_ptr(), maxlen, flag, events_ptr, utf_ptr);
    any_valid || orig_res
  }
}

fn capitalize(symbol: u8) -> u8 {
  CONFIG.encoding.capitalize[symbol as usize]
}

#[allow(dead_code)]
fn lowercast(symbol: u8) -> u8 {
  CONFIG.encoding.lowercast[symbol as usize]
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn simplify_string(src: *const u8) {
  unsafe {
    let mut content = CxxString::from_ptr(src);
    for i in 0..content.len {
      content[i] = CONFIG.encoding.simplify[content[i] as usize];
    }
  }
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn upper_case_string(src: *const u8) {
  unsafe {
    let mut content = CxxString::from_ptr(src);
    for i in 0..content.len {
      content[i] = CONFIG.encoding.uppercase[content[i] as usize]
    }
  }
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn lower_case_string(src: *const u8) {
  unsafe {
    let mut content = CxxString::from_ptr(src);
    for i in 0..content.len {
      content[i] = CONFIG.encoding.lowercase[content[i] as usize]
    }
  }
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn capitalize_string_words(src: *const u8) {
  unsafe {
    let mut bracket_count: i32 = 0;
    let mut content = CxxString::from_ptr(src);
    for i in 0..content.len {
      match content[i] {
        91 => {
          bracket_count += 1;
          continue;
        }
        93 => {
          bracket_count -= 1;
          continue;
        }
        _ => (),
      };
      if bracket_count > 0 {
        continue;
      }
      let mut conf = false;
      if (i > 0 && content[i - 1] == 32 || content[i - 1] == 34)
        || (i >= 2 && content[i - 1] == 39 && (content[i - 2] == 32 || content[i - 2] == 44))
      {
        conf = true;
      }
      if i == 0 || conf {
        content[i] = CONFIG.encoding.uppercase[content[i] as usize];
      }
    }
  }
}

#[cfg_attr(target_os = "windows", hook(by_offset))]
#[cfg_attr(target_os = "linux", hook(by_symbol))]
fn capitalize_string_first_word(src: *const u8) {
  unsafe {
    let mut bracket_count: i32 = 0;
    let mut content = CxxString::from_ptr(src);
    for i in 0..content.len {
      match content[i] {
        91 => {
          bracket_count += 1;
          continue;
        }
        93 => {
          bracket_count -= 1;
          continue;
        }
        _ => (),
      };
      if bracket_count > 0 {
        continue;
      }
      let mut conf = false;
      if (i > 0 && content[i - 1] == 32 || content[i - 1] == 34)
        || (i >= 2 && content[i - 1] == 39 && (content[i - 2] == 32 || content[i - 2] == 44))
      {
        conf = true;
      }
      if i == 0 || conf {
        content[i] = CONFIG.encoding.uppercase[content[i] as usize];
        if content[i] != 32 && content[i] != 34 {
          return;
        }
      }
    }
  }
}
