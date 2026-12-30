use anyhow::Result;
use std::collections::HashMap;
use std::io::prelude::*;

use crate::constants::PATH_DICTIONARY;
use crate::csv;
#[cfg(not(test))]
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
          #[cfg(not(test))]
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
    Ok(Self::build_map(&contents))
  }

  fn build_map(contents: &[u8]) -> HashMap<Vec<u8>, Vec<u8>> {
    let mut map = HashMap::new();
    for (key, mut val) in csv::parse_pairs(contents) {
      if !key.is_empty() && !val.is_empty() {
        val.push(0);
        map.insert(key, val);
      }
    }
    map
  }
}

#[cfg(test)]
mod tests {
  use super::Dictionary;

  #[test]
  fn build_map_skips_empty_and_null_terminates_values() {
    let data = b"\"\",\"Empty\"\n\"Empty\",\"\"\n\"Fog\",\"Brouillard\"\r\n";
    let map = Dictionary::build_map(data);
    assert_eq!(map.len(), 1);
    assert_eq!(map.get(b"Fog".as_slice()), Some(&b"Brouillard\0".to_vec()));
  }
}
