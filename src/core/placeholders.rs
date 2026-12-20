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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sinhala_date_format() {
        let out = apply_date_placeholders(
            "වර්‍ෂ {YYYY}ක් වූ {MMMM_SI} මස {DD} වැනි {dddd_SI}",
            "2026-12-20",
        );
        assert_eq!(out, "වර්‍ෂ 2026ක් වූ දෙසැම්බර් මස 20 වැනි ඉරිදා");
    }
}
