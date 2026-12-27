pub fn parse_pairs(contents: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
  let contents = contents.strip_prefix(b"\xef\xbb\xbf").unwrap_or(contents);
  let mut pairs = Vec::new();
  let mut pos = 0;

  while pos < contents.len() {
    while matches!(contents.get(pos), Some(b'\r' | b'\n')) {
      pos += 1;
    }
    if pos >= contents.len() {
      break;
    }
    let record_start = pos;
    if let Some(pair) = parse_record(contents, &mut pos) {
      pairs.push(pair);
    } else {
      pos = record_start;
      while pos < contents.len() && !matches!(contents[pos], b'\r' | b'\n') {
        pos += 1;
      }
    }
  }
  pairs
}

fn parse_record(contents: &[u8], pos: &mut usize) -> Option<(Vec<u8>, Vec<u8>)> {
  while contents.get(*pos) == Some(&b' ') {
    *pos += 1;
  }
  let key = parse_field(contents, pos)?;
  if contents.get(*pos) != Some(&b',') {
    return None;
  }
  *pos += 1;
  let val = parse_field(contents, pos)?;
  while contents.get(*pos) == Some(&b' ') {
    *pos += 1;
  }
  if *pos < contents.len() && !matches!(contents[*pos], b'\r' | b'\n') {
    return None;
  }
  Some((key, val))
}

fn parse_field(contents: &[u8], pos: &mut usize) -> Option<Vec<u8>> {
  if *pos >= contents.len() || matches!(contents[*pos], b'\r' | b'\n') {
    return None;
  }
  let mut out = Vec::new();
  if contents[*pos] == b'"' {
    *pos += 1;
    while *pos < contents.len() {
      if contents[*pos] == b'"' {
        if contents.get(*pos + 1) == Some(&b'"') {
          out.push(b'"');
          *pos += 2;
        } else {
          *pos += 1;
          return Some(out);
        }
      } else {
        out.push(contents[*pos]);
        *pos += 1;
      }
    }
    None
  } else {
    while *pos < contents.len() && !matches!(contents[*pos], b',' | b'\r' | b'\n') {
      out.push(contents[*pos]);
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
    let data = b"\"Fog\",\"Brouillard\"\r\n\"Fire\",\"Feu\"\r\"Dawn\",\"Aube\"\n\"Night\",\"Nuit\"";
    let pairs = parse_pairs(data);
    assert_eq!(
      pairs,
      vec![
        (b"Fog".to_vec(), b"Brouillard".to_vec()),
        (b"Fire".to_vec(), b"Feu".to_vec()),
        (b"Dawn".to_vec(), b"Aube".to_vec()),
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

  #[test]
  fn strips_utf8_bom_and_surrounding_spaces() {
    let data = b"\xef\xbb\xbf  \"Fog\",\"Brouillard\"  \n\"Fire\",\"Feu\" ";
    let pairs = parse_pairs(data);
    assert_eq!(
      pairs,
      vec![
        (b"Fog".to_vec(), b"Brouillard".to_vec()),
        (b"Fire".to_vec(), b"Feu".to_vec()),
      ]
    );
  }

  #[test]
  fn preserves_line_breaks_inside_quoted_fields() {
    let data = b"\"Fog\",\"Brume\nmatinale\"\r\n\"Mist\",\"Brume\r\ndu matin\"";
    let pairs = parse_pairs(data);
    assert_eq!(
      pairs,
      vec![
        (b"Fog".to_vec(), b"Brume\nmatinale".to_vec()),
        (b"Mist".to_vec(), b"Brume\r\ndu matin".to_vec()),
      ]
    );
  }
}
