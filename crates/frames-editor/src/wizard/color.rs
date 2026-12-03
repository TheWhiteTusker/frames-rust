//! Small colour helpers: parsing and formatting hex.

pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let h = s.trim().strip_prefix('#')?;
    let full = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => h.to_string(),
        _ => return None,
    };
    let n = u32::from_str_radix(&full, 16).ok()?;
    Some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

pub fn is_hex(s: &str) -> bool {
    parse_hex(s).is_some()
}

pub fn to_hex((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The six-digit form that `<input type="color">` needs; black if `s` isn't a colour.
pub fn normalized(s: &str) -> String {
    to_hex(parse_hex(s).unwrap_or((0, 0, 0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats() {
        assert_eq!(parse_hex("#fff"), Some((255, 255, 255)));
        assert_eq!(parse_hex("#0b0d12"), Some((11, 13, 18)));
        assert_eq!(parse_hex("0b0d12"), None);
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(normalized("#abc"), "#aabbcc");
        assert_eq!(normalized("nope"), "#000000");
    }
}
