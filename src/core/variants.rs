use super::roman::from_roman;

/// Returns true if the page string represents an odd page number (supports decimal and Roman numerals).
pub fn is_odd_page(page: &str) -> bool {
    let p = page.trim();
    if let Ok(n) = p.parse::<u32>() {
        return n % 2 == 1;
    }
    if let Some(n) = from_roman(p) {
        return n % 2 == 1;
    }
    true
}

/// Automatically picks a best-fit default variant from `variants` for the given page string.
pub fn get_default_variant_for_page(page: &str, variants: &[String], tabloid_mode: bool) -> String {
    if variants.is_empty() {
        return String::new();
    }
    if variants.len() == 1 {
        return variants[0].clone();
    }

    let p_trim = page.trim();
    let page_num = p_trim.parse::<u32>().ok().or_else(|| from_roman(p_trim));
    let odd = is_odd_page(p_trim);

    // Page 1 preference
    if page_num == Some(1) {
        if let Some(v) = variants.iter().find(|v| {
            let l = v.to_lowercase();
            l.contains("page 1") || l.contains("page one") || l.contains("pg 1") || l.contains("front")
        }) {
            return v.clone();
        }
    }

    // Tabloid preference
    if tabloid_mode {
        let target = if odd { "odd" } else { "even" };
        if let Some(v) = variants.iter().find(|v| {
            let l = v.to_lowercase();
            l.contains("tab") && l.contains(target)
        }) {
            return v.clone();
        }
    }

    // General odd / even match
    let target = if odd { "odd" } else { "even" };
    if let Some(v) = variants.iter().find(|v| v.to_lowercase().contains(target)) {
        return v.clone();
    }

    variants[0].clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_odd_even_and_variant() {
        assert!(is_odd_page("1"));
        assert!(!is_odd_page("2"));
        assert!(is_odd_page("iii"));
        assert!(!is_odd_page("iv"));

        let vars = vec![
            "Page 1".to_string(),
            "Odd".to_string(),
            "Even".to_string(),
            "Tabloid Odd".to_string(),
            "Tabloid Even".to_string(),
        ];
        assert_eq!(get_default_variant_for_page("1", &vars, false), "Page 1");
        assert_eq!(get_default_variant_for_page("3", &vars, false), "Odd");
        assert_eq!(get_default_variant_for_page("4", &vars, false), "Even");
        assert_eq!(get_default_variant_for_page("3", &vars, true), "Tabloid Odd");
        assert_eq!(get_default_variant_for_page("4", &vars, true), "Tabloid Even");
    }
}
