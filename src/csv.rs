pub fn parse_pairs(contents: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
  let mut pairs = Vec::new();
  for raw_line in contents.split(|&b| b == b'\n') {
    let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
    if let Some(pair) = parse_line(line) {
      pairs.push(pair);
    }
  }
  pairs
}

pub fn parse_line(line: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
  if line.is_empty() {
    return None;
  }
  let mut pos = 0;
  let key = parse_field(line, &mut pos)?;
  if line.get(pos) != Some(&b',') {
    return None;
  }
  pos += 1;
  let val = parse_field(line, &mut pos)?;
  if pos != line.len() {
    return None;
  }
  Some((key, val))
}

fn parse_field(line: &[u8], pos: &mut usize) -> Option<Vec<u8>> {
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

#[cfg(test)]
mod tests {
  use super::parse_pairs;

  #[test]
  fn parses_basic_and_crlf_lines() {
    let data = b"\"Fog\",\"Brouillard\"\r\n\"Fire\",\"Feu\"\n\"Night\",\"Nuit\"";
    let pairs = parse_pairs(data);
    assert_eq!(
      pairs,
      vec![
        (b"Fog".to_vec(), b"Brouillard".to_vec()),
        (b"Fire".to_vec(), b"Feu".to_vec()),
        (b"Night".to_vec(), b"Nuit".to_vec()),
      ]
    );
  }

  #[test]
  fn handles_escaped_quotes_and_embedded_delimiters() {
    let data = b"\"a\"\",\"\"b\",\"c\"\",\"\"d\"\n\"quad \"\"\"\"\",\"val\"";
    let pairs = parse_pairs(data);
    assert_eq!(
      pairs,
      vec![
        (b"a\",\"b".to_vec(), b"c\",\"d".to_vec()),
        (b"quad \"\"".to_vec(), b"val".to_vec()),
      ]
    );
  }

  #[test]
  fn skips_malformed_lines() {
    let data = b"\r\n\"Unclosed,\"Val\"\n\"NoComma\"\n\"Extra\",\"Col\",\"Here\"\n\"Ok\",\"Good\"\n";
    let pairs = parse_pairs(data);
    assert_eq!(pairs, vec![(b"Ok".to_vec(), b"Good".to_vec())]);
  }

  #[test]
  fn handles_non_utf8_bytes() {
    let data = b"\"Hot\",\"\x8f\xa0\xae\xaf\"";
    let pairs = parse_pairs(data);
    assert_eq!(pairs, vec![(b"Hot".to_vec(), b"\x8f\xa0\xae\xaf".to_vec())]);
  }
}
