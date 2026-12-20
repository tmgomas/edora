use crate::liberty::config::LibertyPaperConfig;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct LibertyPageEntry {
    pub raw_name: String,
    pub page_num: Option<u32>,
}

/// Zero-dependency HTTP/1.1 GET client to `http://{server_ip}:{port}/pageStatus.php?...`
/// with a strict 2-second timeout (100% Win7/10/11 compatible, no TLS/async overhead).
pub fn fetch_liberty_pages(
    cfg: &LibertyPaperConfig,
    pubdate_dd_mm_yyyy: &str,
) -> Result<Vec<LibertyPageEntry>, String> {
    let addr_str = format!("{}:{}", cfg.server_ip.trim(), cfg.server_port);
    let addr: SocketAddr = addr_str
        .parse()
        .map_err(|_| format!("Invalid Liberty server address: {}", addr_str))?;

    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .map_err(|e| format!("Cannot connect to Liberty {} ({})", addr_str, e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let path = format!(
        "/pageStatus.php?editioncode={}&pubdate={}&publication={}",
        cfg.edition_code.trim(),
        pubdate_dd_mm_yyyy.trim(),
        cfg.publication_param.trim()
    );
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nUser-Agent: Edora/0.1\r\n\r\n",
        path, addr_str
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("HTTP write error: {}", e))?;

    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    let body = String::from_utf8_lossy(&buf);

    Ok(parse_liberty_html(&body, &cfg.page_prefix))
}

/// Parses HTML `<td>` cells from Liberty `pageStatus.php` and extracts matching page entries.
pub fn parse_liberty_html(html: &str, page_prefix: &str) -> Vec<LibertyPageEntry> {
    let mut entries = Vec::new();
    let prefix_low = page_prefix.trim().to_ascii_lowercase();
    let mut rest = html;

    while let Some(td_start) = rest.to_ascii_lowercase().find("<td") {
        rest = &rest[td_start..];
        let Some(gt) = rest.find('>') else {
            break;
        };
        rest = &rest[gt + 1..];
        let Some(td_end) = rest.to_ascii_lowercase().find("</td>") else {
            break;
        };
        let cell_raw = &rest[..td_end];
        rest = &rest[td_end + 5..];

        // Strip inner HTML tags
        let mut clean = String::new();
        let mut in_tag = false;
        for ch in cell_raw.chars() {
            match ch {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => clean.push(ch),
                _ => {}
            }
        }
        let text = clean.trim().to_string();
        if text.is_empty() {
            continue;
        }
        let low = text.to_ascii_lowercase();
        if !prefix_low.is_empty() && low.contains(&prefix_low) {
            let page_num = extract_page_number(&text, &prefix_low);
            if !entries.iter().any(|e: &LibertyPageEntry| e.raw_name == text) {
                entries.push(LibertyPageEntry {
                    raw_name: text,
                    page_num,
                });
            }
        }
    }

    entries
}

fn extract_page_number(raw: &str, prefix_low: &str) -> Option<u32> {
    let low = raw.to_ascii_lowercase();
    let idx = low.find(prefix_low)?;
    let after = &raw[idx + prefix_low.len()..];
    let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u32>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_liberty_html() {
        let html = "<table><tr><td>1: CDN-Page-1</td><td>OK</td></tr><tr><td>2: CDN-Page-111</td></tr><tr><td>17: CDN-Page-17-BW</td></tr></table>";
        let res = parse_liberty_html(html, "CDN-Page-");
        assert_eq!(res.len(), 3);
        assert_eq!(res[0].page_num, Some(1));
        assert_eq!(res[1].page_num, Some(111));
        assert_eq!(res[2].page_num, Some(17));
    }
}
