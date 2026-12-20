use crate::models::{SkipDate, VolumeConfig};
use chrono::{Datelike, Duration, NaiveDate, Weekday};

#[derive(Debug, Clone)]
pub struct VolumeResult {
    pub volume: i32,
    pub issue: i32,
    pub skip_banner: Option<String>,
}

fn is_skip_day(paper_prefix: &str, date: NaiveDate, skip_dates: &[SkipDate]) -> Option<String> {
    let prefix = paper_prefix.trim().to_ascii_lowercase();
    let date_str = date.format("%Y-%m-%d").to_string();

    if let Some(holiday) = skip_dates.iter().find(|s| s.date == date_str) {
        let reason = if holiday.reason.trim().is_empty() {
            "Holiday".to_string()
        } else {
            holiday.reason.trim().to_string()
        };
        return Some(format!("HOLIDAY SKIP ({})", reason));
    }

    let wd = date.weekday();
    match prefix.as_str() {
        "cdn" => {
            if wd == Weekday::Sun {
                return Some("SUNDAY SKIP".to_string());
            }
        }
        "din" | "tkn" => {
            if wd == Weekday::Sat || wd == Weekday::Sun {
                return Some("WEEKEND SKIP".to_string());
            }
        }
        "suo" | "sil" | "vrm" => {
            if wd != Weekday::Sun {
                return Some("WEEKDAY SKIP".to_string());
            }
        }
        _ => {}
    }

    None
}

/// Calculates Volume & Issue number day-by-day from `volume_config` up to `target_date`.
pub fn calculate_volume_issue(
    paper_prefix: &str,
    target_date_str: &str,
    config: &VolumeConfig,
    skip_dates: &[SkipDate],
) -> Option<VolumeResult> {
    let base_date = NaiveDate::parse_from_str(config.base_date.trim(), "%Y-%m-%d").ok()?;
    let target_date = NaiveDate::parse_from_str(target_date_str.trim(), "%Y-%m-%d").ok()?;

    let skip_banner = is_skip_day(paper_prefix, target_date, skip_dates);

    if target_date == base_date {
        return Some(VolumeResult {
            volume: config.base_volume,
            issue: config.base_issue,
            skip_banner,
        });
    }

    let mut issue = config.base_issue;
    if target_date > base_date {
        let mut cursor = base_date + Duration::days(1);
        while cursor <= target_date {
            if is_skip_day(paper_prefix, cursor, skip_dates).is_none() {
                issue += 1;
            }
            cursor += Duration::days(1);
        }
    } else {
        let mut cursor = base_date - Duration::days(1);
        while cursor >= target_date {
            if is_skip_day(paper_prefix, cursor, skip_dates).is_none() {
                issue -= 1;
            }
            cursor -= Duration::days(1);
        }
    }

    let year_diff = target_date.year() - base_date.year();
    let volume = config.base_volume + year_diff;

    Some(VolumeResult {
        volume,
        issue,
        skip_banner,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cdn_skips_sundays() {
        let cfg = VolumeConfig {
            base_date: "2026-12-19".into(), // Saturday
            base_volume: 109,
            base_issue: 100,
        };
        let sun = calculate_volume_issue("cdn", "2026-12-20", &cfg, &[]).unwrap();
        assert_eq!(sun.skip_banner.as_deref(), Some("SUNDAY SKIP"));
        assert_eq!(sun.issue, 100);

        let mon = calculate_volume_issue("cdn", "2026-12-21", &cfg, &[]).unwrap();
        assert!(mon.skip_banner.is_none());
        assert_eq!(mon.issue, 101);
    }

    #[test]
    fn test_suo_skips_weekdays() {
        let cfg = VolumeConfig {
            base_date: "2026-12-13".into(), // Sunday
            base_volume: 45,
            base_issue: 10,
        };
        let wed = calculate_volume_issue("suo", "2026-12-16", &cfg, &[]).unwrap();
        assert_eq!(wed.skip_banner.as_deref(), Some("WEEKDAY SKIP"));

        let next_sun = calculate_volume_issue("suo", "2026-12-20", &cfg, &[]).unwrap();
        assert!(next_sun.skip_banner.is_none());
        assert_eq!(next_sun.issue, 11);
    }
}
