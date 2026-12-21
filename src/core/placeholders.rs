use chrono::{Datelike, NaiveDate, Weekday};

pub fn sinhala_month(month: u32) -> &'static str {
    match month {
        1 => "ජනවාරි",
        2 => "පෙබරවාරි",
        3 => "මාර්තු",
        4 => "අප්‍රේල්",
        5 => "මැයි",
        6 => "ජූනි",
        7 => "ජූලි",
        8 => "අගෝස්තු",
        9 => "සැප්තැම්බර්",
        10 => "ඔක්තෝබර්",
        11 => "නොවැම්බර්",
        12 => "දෙසැම්බර්",
        _ => "",
    }
}

pub fn sinhala_weekday(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Mon => "සඳුදා",
        Weekday::Tue => "අඟහරුවාදා",
        Weekday::Wed => "බදාදා",
        Weekday::Thu => "බ්‍රහස්පතින්දා",
        Weekday::Fri => "සිකුරාදා",
        Weekday::Sat => "සෙනසුරාදා",
        Weekday::Sun => "ඉරිදා",
    }
}

pub fn english_month(month: u32) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

pub fn english_weekday(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Mon => "Monday",
        Weekday::Tue => "Tuesday",
        Weekday::Wed => "Wednesday",
        Weekday::Thu => "Thursday",
        Weekday::Fri => "Friday",
        Weekday::Sat => "Saturday",
        Weekday::Sun => "Sunday",
    }
}

/// Replaces supported date placeholders (`{YYYY}`, `{YY}`, `{MM}`, `{DD}`, `{D}`, `{MMMM_SI}`, `{dddd_SI}`, `{MMMM_EN}`, `{dddd_EN}`).
pub fn apply_date_placeholders(template: &str, date_str: &str) -> String {
    let Ok(date) = NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d") else {
        return template.to_string();
    };
    let yyyy = format!("{:04}", date.year());
    let yy = format!("{:02}", date.year() % 100);
    let mm = format!("{:02}", date.month());
    let dd = format!("{:02}", date.day());
    let d = format!("{}", date.day());

    template
        .replace("{YYYY}", &yyyy)
        .replace("{YY}", &yy)
        .replace("{MM}", &mm)
        .replace("{DD}", &dd)
        .replace("{D}", &d)
        .replace("{MMMM_SI}", sinhala_month(date.month()))
        .replace("{dddd_SI}", sinhala_weekday(date.weekday()))
        .replace("{MMMM_EN}", english_month(date.month()))
        .replace("{dddd_EN}", english_weekday(date.weekday()))
}

/// Returns the built-in `(<Date_line>, <date_line_tab>)` values for a publication.
/// Matches the Editorial Production Hub defaults per paper prefix/id.
pub fn default_date_lines(paper_prefix: &str, paper_id: &str, date_str: &str) -> (String, String) {
    let code = {
        let p = paper_prefix.trim().to_ascii_lowercase();
        if !p.is_empty() {
            p
        } else {
            paper_id.trim().to_ascii_lowercase()
        }
    };

    match code.as_str() {
        "din" => {
            let main = apply_date_placeholders("{YYYY} {MMMM_SI} {DD} {dddd_SI}", date_str);
            let tab = apply_date_placeholders(
                "වර්‍ෂ {YYYY}ක් වූ {MMMM_SI} මස {DD} වැනිදා {dddd_SI}",
                date_str,
            );
            (main, tab)
        }
        "sil" => {
            let formal = apply_date_placeholders(
                "වර්‍ෂ {YYYY}ක් වූ {MMMM_SI} මස {DD} වැනිදා {dddd_SI}",
                date_str,
            );
            (formal.clone(), formal)
        }
        "suo" => {
            let main = apply_date_placeholders("{MMMM_EN} {D}, {YYYY}", date_str);
            (main.clone(), main)
        }
        "vrm" | "sen" => {
            let main =
                apply_date_placeholders("{dddd_EN} {MMMM_EN} {D}, {YYYY}", date_str).to_uppercase();
            (main.clone(), main)
        }
        "tkn" | "thinakaran" => {
            let main = apply_date_placeholders("{DD}\u{2013}{MM}\u{2013}{YYYY}", date_str);
            (main.clone(), main)
        }
        // "cdn" (Daily News) and default fallback
        _ => {
            let main = apply_date_placeholders("{dddd_EN}, {MMMM_EN} {D}, {YYYY}", date_str);
            (main.clone(), main)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sinhala_date_format() {
        let out = apply_date_placeholders(
            "වර්‍ෂ {YYYY}ක් වූ {MMMM_SI} මස {DD} වැනිදා {dddd_SI}",
            "2026-09-07",
        );
        assert_eq!(out, "වර්‍ෂ 2026ක් වූ සැප්තැම්බර් මස 07 වැනිදා සඳුදා");
    }

    #[test]
    fn test_default_date_lines_by_paper() {
        assert_eq!(
            default_date_lines("cdn", "cdn", "2026-09-07"),
            (
                "Monday, September 7, 2026".to_string(),
                "Monday, September 7, 2026".to_string()
            )
        );
        assert_eq!(
            default_date_lines("Din", "din", "2026-09-07"),
            (
                "2026 සැප්තැම්බර් 07 සඳුදා".to_string(),
                "වර්‍ෂ 2026ක් වූ සැප්තැම්බර් මස 07 වැනිදා සඳුදා".to_string()
            )
        );
        assert_eq!(
            default_date_lines("sil", "sil", "2026-09-06"),
            (
                "වර්‍ෂ 2026ක් වූ සැප්තැම්බර් මස 06 වැනිදා ඉරිදා".to_string(),
                "වර්‍ෂ 2026ක් වූ සැප්තැම්බර් මස 06 වැනිදා ඉරිදා".to_string()
            )
        );
        assert_eq!(
            default_date_lines("suo", "suo", "2026-09-07"),
            (
                "September 7, 2026".to_string(),
                "September 7, 2026".to_string()
            )
        );
        assert_eq!(
            default_date_lines("vrm", "vrm", "2026-09-06"),
            (
                "SUNDAY SEPTEMBER 6, 2026".to_string(),
                "SUNDAY SEPTEMBER 6, 2026".to_string()
            )
        );
        assert_eq!(
            default_date_lines("TKN", "thinakaran", "2026-09-07"),
            ("07–09–2026".to_string(), "07–09–2026".to_string())
        );
    }
}
