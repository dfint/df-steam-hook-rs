use anyhow::{anyhow, Result};
use std::fmt::Debug;

pub struct PatternSpec<Id> {
  pub id: Id,
  pub expected_count: usize,
  pub pattern: Vec<Option<u8>>,
}

pub fn parse_pattern(spec: &str) -> Result<Vec<Option<u8>>> {
  spec
    .split_whitespace()
    .map(|tok| {
      if tok == "??" {
        Ok(None)
      } else {
        Ok(Some(u8::from_str_radix(tok, 16)?))
      }
    })
    .collect()
}

fn matches_pattern(slice: &[u8], pattern: &[Option<u8>]) -> bool {
  if slice.len() < pattern.len() {
    return false;
  }
  for (byte, expected) in slice.iter().zip(pattern.iter()) {
    if let Some(b) = expected {
      if byte != b {
        return false;
      }
    }
  }
  true
}

pub fn scan_patterns<Id: Copy + Debug>(
  bytes: &[u8],
  base_addr: usize,
  raw_patterns: &[(Id, usize, &str)],
) -> Result<Vec<(Id, Vec<usize>)>> {
  let specs: Vec<PatternSpec<Id>> = raw_patterns
    .iter()
    .map(|(id, expected_count, raw)| {
      Ok(PatternSpec {
        id: *id,
        expected_count: *expected_count,
        pattern: parse_pattern(raw)?,
      })
    })
    .collect::<Result<Vec<_>>>()?;

  let mut by_first_byte: [Vec<usize>; 256] = std::array::from_fn(|_| Vec::new());
  for (idx, spec) in specs.iter().enumerate() {
    let first = spec
      .pattern
      .first()
      .and_then(|b| *b)
      .ok_or_else(|| anyhow!("pattern {:?} must start with a concrete byte", spec.id))?;
    by_first_byte[first as usize].push(idx);
  }

  let mut matches: Vec<Vec<usize>> = vec![Vec::new(); specs.len()];
  for (offset, &byte) in bytes.iter().enumerate() {
    for &spec_idx in &by_first_byte[byte as usize] {
      if matches_pattern(&bytes[offset..], &specs[spec_idx].pattern) {
        matches[spec_idx].push(base_addr + offset);
      }
    }
  }

  for (spec, found) in specs.iter().zip(matches.iter()) {
    if found.len() != spec.expected_count {
      return Err(anyhow!(
        "pattern {:?} matched {} times (expected {})",
        spec.id,
        found.len(),
        spec.expected_count
      ));
    }
  }

  Ok(specs.into_iter().map(|s| s.id).zip(matches).collect())
}
