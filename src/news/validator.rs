use chrono::{DateTime, Duration, Utc};
use sha2::{Digest, Sha256};
use url::Url;

use crate::constants::MAX_FUTURE_SKEW_HOURS;
use crate::error::{AppError, AppResult};
use crate::news::model::{Article, RawArticle};

const TRACKING_PARAMS: [&str; 12] = [
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "fbclid",
    "gclid",
    "yclid",
    "mc_cid",
    "mc_eid",
    "ref_src",
];

pub fn normalize_url(raw: &str) -> AppResult<String> {
    let mut url = Url::parse(raw.trim())
        .map_err(|error| AppError::Validation(format!("URL tidak valid: {raw} ({error})")))?;
    match url.scheme() {
        "http" | "https" => {}
        scheme => {
            return Err(AppError::Validation(format!(
                "URL harus http/https, bukan '{scheme}'."
            )));
        }
    }
    url.set_fragment(None);

    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(key, _)| !TRACKING_PARAMS.contains(&key.as_ref()))
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();

    if pairs.is_empty() {
        url.set_query(None);
    } else {
        let query = pairs
            .iter()
            .map(|(key, value)| format!("{}={}", key, value))
            .collect::<Vec<_>>()
            .join("&");
        url.set_query(Some(&query));
    }

    Ok(url.to_string())
}

pub fn clean_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            _ => out.push(ch),
        }
    }

    let decoded = decode_entities(&out);
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn build_article(raw: RawArticle, discovered_at: DateTime<Utc>) -> AppResult<Article> {
    let title = clean_text(&raw.title);
    if title.trim().is_empty() {
        return Err(AppError::Validation(
            "Artikel tanpa judul tidak disimpan.".to_string(),
        ));
    }

    let canonical_url = normalize_url(&raw.url)?;
    let description = clean_text(&raw.description);

    let published_at = raw.published_at;
    if let Some(published_at) = published_at {
        let skew = Duration::hours(MAX_FUTURE_SKEW_HOURS);
        if published_at > discovered_at + skew {
            return Err(AppError::Validation(
                "Tanggal publikasi terlalu jauh di masa depan.".to_string(),
            ));
        }
    }

    let mut hasher = Sha256::new();
    hasher.update(title.as_bytes());
    hasher.update(b"\0");
    hasher.update(canonical_url.as_bytes());
    hasher.update(b"\0");
    hasher.update(description.as_bytes());
    let content_hash = hex_string(&hasher.finalize());

    Ok(Article {
        guid: raw.guid,
        canonical_url,
        title,
        description,
        source_name: raw.source_name,
        source_url: raw.source_url,
        category: raw.category,
        published_at,
        published_at_estimated: published_at.is_none(),
        discovered_at,
        content_hash,
    })
}

fn decode_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' {
            let entity = (i + 1..(i + 12).min(chars.len()))
                .find(|&j| chars[j] == ';')
                .and_then(|semi| {
                    let name: String = chars[i + 1..semi].iter().collect();
                    entity_replacement(&name).map(|replacement| (semi, replacement))
                });
            if let Some((semi, replacement)) = entity {
                out.push_str(replacement);
                i = semi + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn entity_replacement(name: &str) -> Option<&'static str> {
    match name {
        "amp" => Some("&"),
        "lt" => Some("<"),
        "gt" => Some(">"),
        "quot" => Some("\""),
        "apos" => Some("'"),
        "nbsp" => Some(" "),
        "hellip" => Some("..."),
        "mdash" => Some("-"),
        "ndash" => Some("-"),
        _ => None,
    }
}

fn hex_string(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
