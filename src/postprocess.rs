use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use anyhow::{anyhow, Result};
use mlua::{Function, Lua, RegistryKey, Table};

use crate::config::CONFIG;
use crate::constants::PATH_POSTPROCESS;
use crate::encoding::Encoding;

const MAX_CACHE_ENTRIES: usize = 16_384;

#[static_init::dynamic]
pub static POSTPROCESSOR: Postprocessor = Postprocessor::new(PATH_POSTPROCESS, &CONFIG.encoding);

struct EncodingCodec {
  byte_to_char: [char; 256],
  char_to_byte: HashMap<char, u8>,
  pua_base: u32,
}

impl EncodingCodec {
  fn from_encoding(encoding: &Encoding) -> Self {
    let mut char_to_byte = HashMap::new();
    for (&utf_le, &df_byte) in &encoding.utf {
      if let Some(ch) = utf_key_to_char(utf_le) {
        char_to_byte.insert(ch, df_byte);
      }
    }

    // Pick a 128-codepoint Supplementary PUA-B slice that does not collide with any configured char.
    let pua_base = (0x10_0000..=0x10_FF00)
      .rev()
      .step_by(0x100)
      .find(|&base| {
        (0x80u32..=0xFF).all(|offset| char::from_u32(base + offset).is_some_and(|ch| !char_to_byte.contains_key(&ch)))
      })
      .unwrap_or(0x10_FF00);

    let mut byte_to_char = core::array::from_fn(|i| {
      if i < 0x80 {
        i as u8 as char
      } else {
        char::from_u32(pua_base + i as u32).unwrap_or('\u{FFFD}')
      }
    });

    for (&utf_le, &df_byte) in &encoding.utf {
      if df_byte >= 0x80 {
        if let Some(ch) = utf_key_to_char(utf_le) {
          byte_to_char[df_byte as usize] = ch;
        }
      }
    }

    Self {
      byte_to_char,
      char_to_byte,
      pua_base,
    }
  }

  fn decode(&self, bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
      out.push(self.byte_to_char[b as usize]);
    }
    out
  }

  fn encode(&self, text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
      if ch.is_ascii() {
        out.push(ch as u8);
      } else if let Some(&b) = self.char_to_byte.get(&ch) {
        out.push(b);
      } else {
        let cp = ch as u32;
        if (self.pua_base + 0x80..=self.pua_base + 0xFF).contains(&cp) {
          out.push((cp - self.pua_base) as u8);
        } else {
          return None;
        }
      }
    }
    Some(out)
  }
}

fn utf_key_to_char(key: u32) -> Option<char> {
  let bytes = key.to_le_bytes();
  let len = bytes.iter().rposition(|&b| b != 0).map_or(1, |i| i + 1);
  let s = std::str::from_utf8(&bytes[..len]).ok()?;
  let mut chars = s.chars();
  let ch = chars.next()?;
  if chars.next().is_some() {
    return None;
  }
  Some(ch)
}

struct PostprocessorInner {
  lua: Lua,
  func_key: RegistryKey,
  codec: EncodingCodec,
  cache: HashMap<Vec<u8>, Option<Vec<u8>>>,
}

pub struct Postprocessor {
  inner: Option<Mutex<PostprocessorInner>>,
}

impl Postprocessor {
  pub fn new(path: &str, encoding: &Encoding) -> Self {
    if !encoding.parsed {
      log::info!("encoding not parsed, Lua postprocessing disabled");
      return Self { inner: None };
    }
    if !Path::new(path).exists() {
      log::info!("postprocess script not found at {path}, Lua postprocessing disabled");
      return Self { inner: None };
    }
    match Self::load(path, encoding) {
      Ok(inner) => {
        log::info!("loaded Lua postprocess script from {path}");
        Self {
          inner: Some(Mutex::new(inner)),
        }
      }
      Err(err) => {
        log::error!("unable to load Lua postprocess script {path}: {err}");
        Self { inner: None }
      }
    }
  }

  fn load(path: &str, encoding: &Encoding) -> Result<PostprocessorInner> {
    let script = std::fs::read_to_string(path)?;
    Self::from_script(&script, path, encoding)
  }

  fn from_script(script: &str, name: &str, encoding: &Encoding) -> Result<PostprocessorInner> {
    let lua = Lua::new();
    let module: Table = lua.load(script).set_name(name).eval()?;
    let func: Function = module.get("postprocess").map_err(|e| anyhow!("missing postprocess(text) function: {e}"))?;
    let func_key = lua.create_registry_value(func)?;
    Ok(PostprocessorInner {
      lua,
      func_key,
      codec: EncodingCodec::from_encoding(encoding),
      cache: HashMap::new(),
    })
  }

  /// Runs `postprocess(text)` on DF-encoded bytes without trailing NUL.
  /// Returns `Some(bytes_with_nul)` only when the string was modified.
  pub fn process_bytes(&self, input: &[u8]) -> Option<Vec<u8>> {
    if input.is_empty() {
      return None;
    }
    let mutex = self.inner.as_ref()?;
    let mut inner = mutex.lock().ok()?;

    if let Some(cached) = inner.cache.get(input) {
      return cached.clone();
    }

    let result = Self::eval_uncached(&inner, input);
    if inner.cache.len() >= MAX_CACHE_ENTRIES {
      inner.cache.clear();
    }
    inner.cache.insert(input.to_vec(), result.clone());
    result
  }

  fn eval_uncached(inner: &PostprocessorInner, input: &[u8]) -> Option<Vec<u8>> {
    let utf8_in = inner.codec.decode(input);
    log::debug!("postprocess input: {:?}", utf8_in);
    let func: Function = inner.lua.registry_value(&inner.func_key).ok()?;
    let utf8_out: String = match func.call(utf8_in.as_str()) {
      Ok(s) => s,
      Err(err) => {
        log::error!("Lua postprocess error: {err}");
        return None;
      }
    };

    if utf8_out == utf8_in {
      return None;
    }

    log::debug!("postprocess output: {:?} -> {:?}", utf8_in, utf8_out);

    let mut df_out = match inner.codec.encode(&utf8_out) {
      Some(bytes) => bytes,
      None => {
        log::warn!("Lua postprocess produced unencodable characters, keeping original");
        return None;
      }
    };
    df_out.push(0);
    Some(df_out)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn make_test_encoding() -> Encoding {
    // Packed little-endian UTF-8 bytes as stored in real encoding.toml [maps.utf]
    let toml = r#"
      [maps.capitalize]
      [maps.lowercast]
      [maps.simplify]
      [maps.uppercase]
      [maps.lowercase]
      [maps.utf]
      "37584" = 194 # В (0xD0 0x92 -> 0x92D0 = 37584)
      "46544" = 229 # е
      "46288" = 228 # д
      "32977" = 240 # р
      "48848" = 238 # о
      "37329" = 184 # ё
      "45264" = 224 # а
    "#;
    Encoding::parse_str(toml).unwrap()
  }

  #[test]
  fn codec_roundtrips_mapped_and_unmapped_bytes() {
    let enc = make_test_encoding();
    let codec = EncodingCodec::from_encoding(&enc);
    // "Ведроs" + unmapped byte 0xAB
    let df_bytes = [194, 229, 228, 240, 238, b's', 0xAB];
    let decoded = codec.decode(&df_bytes);
    assert!(decoded.starts_with("Ведроs"));
    assert_eq!(codec.encode(&decoded), Some(df_bytes.to_vec()));
  }

  #[test]
  fn postprocessor_transforms_and_caches() {
    let enc = make_test_encoding();
    let script = r#"
      local M = {}
      function M.postprocess(text)
        if text == "Ведроs" then
          return "Вёдра"
        end
        return text
      end
      return M
    "#;
    let inner = Postprocessor::from_script(script, "test.lua", &enc).unwrap();
    let pp = Postprocessor {
      inner: Some(Mutex::new(inner)),
    };

    // "Ведроs" -> "Вёдра\0"
    let out = pp.process_bytes(&[194, 229, 228, 240, 238, b's']);
    assert_eq!(out, Some(vec![194, 184, 228, 240, 224, 0]));

    // Unchanged string returns None
    assert_eq!(pp.process_bytes(b"Remains"), None);
    // Cached hit returns same result
    assert_eq!(
      pp.process_bytes(&[194, 229, 228, 240, 238, b's']),
      Some(vec![194, 184, 228, 240, 224, 0])
    );
  }

  #[test]
  fn codec_avoids_collision_with_explicit_pua_mapping() {
    let mut enc = Encoding::default();
    enc.parsed = true;
    let mut buf = [0u8; 4];
    let _ = '\u{10FFAB}'.encode_utf8(&mut buf);
    enc.utf.insert(u32::from_le_bytes(buf), 0xCD);

    let codec = EncodingCodec::from_encoding(&enc);
    let decoded = codec.decode(&[0xAB, 0xCD, b'a']);
    assert_eq!(codec.encode(&decoded), Some(vec![0xAB, 0xCD, b'a']));
  }
}
