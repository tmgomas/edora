/// Converts a positive integer to lowercase Roman numeral string (e.g., 1 -> "i", 4 -> "iv", 9 -> "ix").
pub fn to_roman(mut num: u32) -> String {
    if num == 0 {
        return String::new();
    }
    let table = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut result = String::new();
    for &(value, symbol) in &table {
        while num >= value {
            result.push_str(symbol);
            num -= value;
        }
    }
    result
}

/// Parses a Roman numeral string (case-insensitive) into a positive integer.
pub fn from_roman(s: &str) -> Option<u32> {
    let trimmed = s.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    let mut total: i32 = 0;
    let mut prev: i32 = 0;
    for ch in trimmed.chars().rev() {
        let val = match ch {
            'i' => 1,
            'v' => 5,
            'x' => 10,
            'l' => 50,
            'c' => 100,
            'd' => 500,
            'm' => 1000,
            _ => return None,
        };
        if val < prev {
            total -= val;
        } else {
            total += val;
        }
        prev = val;
    }
    if total > 0 {
        Some(total as u32)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roman_roundtrip() {
        for n in 1..=100 {
            let r = to_roman(n);
            assert_eq!(from_roman(&r), Some(n));
        }
        assert_eq!(to_roman(1), "i");
        assert_eq!(to_roman(4), "iv");
        assert_eq!(to_roman(9), "ix");
        assert_eq!(to_roman(14), "xiv");
        assert_eq!(to_roman(28), "xxviii");
        assert_eq!(from_roman("invalid"), None);
    }
}
