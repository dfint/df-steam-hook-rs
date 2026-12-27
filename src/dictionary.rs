use anyhow::Result;
use std::collections::HashMap;
use std::io::prelude::*;

use crate::constants::PATH_DICTIONARY;
use crate::utils;

#[static_init::dynamic]
pub static DICTIONARY: Dictionary = Dictionary::new(PATH_DICTIONARY);

#[allow(dead_code)]
pub struct Dictionary {
  map: HashMap<Vec<u8>, Vec<u8>>,
  path: &'static str,
}

impl Dictionary {
  pub fn new(path: &'static str) -> Self {
    Self {
      map: match Dictionary::load(path) {
        Ok(value) => value,
        Err(_) => {
          log::error!("unable to load dictionary {path}");
          utils::message_box(
            "dfint hook error",
            format!("Unable to load dictionary {path}").as_str(),
            utils::MessageIconType::Warning,
          );
          HashMap::<Vec<u8>, Vec<u8>>::new()
        }
      },
      path,
    }
  }

  pub fn get(&self, key: &[u8]) -> Option<&Vec<u8>> {
    self.map.get(key)
  }

  pub fn size(&self) -> usize {
    self.map.len()
  }

  pub fn _data(&self) -> &HashMap<Vec<u8>, Vec<u8>> {
    &self.map
  }

  pub fn _reload(&mut self) -> Result<()> {
    self.map = Self::load(self.path)?;
    Ok(())
  }

  fn load(path: &str) -> Result<HashMap<Vec<u8>, Vec<u8>>> {
    let mut file = std::fs::File::open(path)?;
    let mut contents: Vec<u8> = Vec::new();
    file.read_to_end(&mut contents)?;
    Ok(Self::parse_csv(&contents))
  }

  fn parse_csv(contents: &[u8]) -> HashMap<Vec<u8>, Vec<u8>> {
    let mut map = HashMap::new();
    for raw_line in contents.split(|&b| b == b'\n') {
      let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
      if let Some((key, mut val)) = Self::parse_csv_line(line) {
        if !key.is_empty() && !val.is_empty() {
          val.push(0);
          map.insert(key, val);
        }
      }
    }
    map
  }

  fn parse_csv_line(line: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if line.is_empty() {
      return None;
    }
    let mut pos = 0;
    let key = Self::parse_csv_field(line, &mut pos)?;
    if line.get(pos) != Some(&b',') {
      return None;
    }
    pos += 1;
    let val = Self::parse_csv_field(line, &mut pos)?;
    if pos != line.len() {
      return None;
    }
    Some((key, val))
  }

  fn parse_csv_field(line: &[u8], pos: &mut usize) -> Option<Vec<u8>> {
    if *pos >= line.len() {
      return None;
    }
    let mut out = Vec::new();
    if line[*pos] == b'"' {
      *pos += 1;
      while *pos < line.len() {
        if line[*pos] == b'"' {
          if line.get(*pos + 1) == Some(&b'"') {
            out.push(b'"');
            *pos += 2;
          } else {
            *pos += 1;
            return Some(out);
          }
        } else {
          out.push(line[*pos]);
          *pos += 1;
        }
      }
      None
    } else {
      while *pos < line.len() && line[*pos] != b',' {
        out.push(line[*pos]);
        *pos += 1;
      }
      Some(out)
    }
  }
}

#[cfg(test)]
mod tests {
  use super::Dictionary;

  #[test]
  fn parses_basic_and_crlf_lines() {
    let data = b"\"Fog\",\"Brouillard\"\r\n\"Fire\",\"Feu\"\n\"Night\",\"Nuit\"";
    let map = Dictionary::parse_csv(data);
    assert_eq!(map.get(b"Fog".as_slice()), Some(&b"Brouillard\0".to_vec()));
    assert_eq!(map.get(b"Fire".as_slice()), Some(&b"Feu\0".to_vec()));
    assert_eq!(map.get(b"Night".as_slice()), Some(&b"Nuit\0".to_vec()));
    assert_eq!(map.len(), 3);
  }

  #[test]
  fn handles_escaped_quotes_and_embedded_delimiters() {
    let data = b"\"a\"\",\"\"b\",\"c\"\",\"\"d\"\n\"quad \"\"\"\"\",\"val\"";
    let map = Dictionary::parse_csv(data);
    assert_eq!(map.get(b"a\",\"b".as_slice()), Some(&b"c\",\"d\0".to_vec()));
    assert_eq!(map.get(b"quad \"\"".as_slice()), Some(&b"val\0".to_vec()));
  }

  #[test]
  fn skips_empty_and_malformed_lines() {
    let data = b"\r\n\"\",\"Empty\"\n\"Empty\",\"\"\n\"Unclosed,\"Val\"\n\"NoComma\"\n\"Ok\",\"Good\"\n";
    let map = Dictionary::parse_csv(data);
    assert_eq!(map.len(), 1);
    assert_eq!(map.get(b"Ok".as_slice()), Some(&b"Good\0".to_vec()));
  }

  #[test]
  fn handles_non_utf8_bytes() {
    let data = b"\"Hot\",\"\x8f\xa0\xae\xaf\"";
    let map = Dictionary::parse_csv(data);
    assert_eq!(map.get(b"Hot".as_slice()), Some(&b"\x8f\xa0\xae\xaf\0".to_vec()));
  }
}
