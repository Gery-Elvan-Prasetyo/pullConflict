use chrono::{DateTime, Utc};
use url::Url;

use pullconflict::news::parser::parse_feed;
use pullconflict::sources::FeedSource;

fn source() -> FeedSource {
    FeedSource {
        name: "Contoh Sumber".to_string(),
        url: "https://contoh.com/feed".to_string(),
        category: "Umum".to_string(),
        priority: 1,
        enabled: true,
    }
}

#[test]
fn rss_feed_parses_entry() {
    let xml = r#"
<?xml version="1.0" encoding="UTF-8" ?>
<rss version="2.0">
<channel>
  <title>Contoh</title>
  <item>
    <title>Rust 2024 rilis</title>
    <link>https://contoh.com/rust-2024</link>
    <guid>https://contoh.com/rust-2024</guid>
    <description>Deskripsi artikel Rust.</description>
    <pubDate>Mon, 21 Dec 2026 10:00:00 +0000</pubDate>
  </item>
</channel>
</rss>
"#;

    let articles = parse_feed(xml.as_bytes(), &source()).expect("parse");
    assert_eq!(articles.len(), 1);
    let article = &articles[0];
    assert_eq!(article.title, "Rust 2024 rilis");
    assert_eq!(article.url, "https://contoh.com/rust-2024");
    assert_eq!(
        article.guid.as_deref(),
        Some("https://contoh.com/rust-2024")
    );
    assert!(article.description.contains("Rust"));
    assert!(article.published_at.is_some());
    assert_eq!(article.source_name, "Contoh Sumber");
    assert!(article.category == "Umum");

    let published = article.published_at.unwrap();
    let expected: DateTime<Utc> = DateTime::parse_from_rfc2822("Mon, 21 Dec 2026 10:00:00 +0000")
        .unwrap()
        .with_timezone(&Utc);
    assert_eq!(published, expected);
}

#[test]
fn atom_feed_parses_entry() {
    let xml = r#"
<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Contoh Atom</title>
  <entry>
    <title>Artikel Atom</title>
    <link href="https://contoh.com/atom-artikel"/>
    <id>tag:contoh.com,2026:/atom-artikel</id>
    <summary>Deskripsi artikel Atom.</summary>
    <published>2026-12-21T10:00:00Z</published>
  </entry>
</feed>
"#;

    let articles = parse_feed(xml.as_bytes(), &source()).expect("parse");
    assert_eq!(articles.len(), 1);
    let article = &articles[0];
    assert_eq!(article.title, "Artikel Atom");
    assert_eq!(article.url, "https://contoh.com/atom-artikel");
    assert_eq!(
        article.guid.as_deref(),
        Some("tag:contoh.com,2026:/atom-artikel")
    );
    assert_eq!(article.description, "Deskripsi artikel Atom.");

    let published: DateTime<Utc> = DateTime::parse_from_rfc3339("2026-12-21T10:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    assert_eq!(article.published_at, Some(published));
}

#[test]
fn invalid_xml_is_error() {
    let error = parse_feed(b"<rss><invalid", &source()).expect_err("must fail");
    assert!(error.to_string().contains("Contoh Sumber"));
}

#[test]
fn entry_without_title_is_skipped() {
    let xml = r#"
<?xml version="1.0" encoding="UTF-8" ?>
<rss version="2.0">
<channel>
  <title>Contoh</title>
  <item>
    <link>https://contoh.com/artikel-1</link>
    <description>Tanpa judul</description>
  </item>
  <item>
    <title>Judul ada</title>
    <link>https://contoh.com/artikel-2</link>
    <description>Judul ada deskripsi</description>
  </item>
</channel>
</rss>
"#;

    let articles = parse_feed(xml.as_bytes(), &source()).expect("parse");
    assert_eq!(articles.len(), 1);
    assert_eq!(articles[0].url, "https://contoh.com/artikel-2");
}

#[test]
fn entry_without_valid_url_is_skipped() {
    let xml = r#"
<?xml version="1.0" encoding="UTF-8" ?>
<rss version="2.0">
<channel>
  <title>Contoh</title>
  <item>
    <title>Tanpa URL</title>
    <description>Deskripsi</description>
  </item>
</channel>
</rss>
"#;

    let articles = parse_feed(xml.as_bytes(), &source()).expect("parse");
    assert_eq!(articles.len(), 0);
}

#[test]
fn missing_date_yields_none() {
    let xml = r#"
<?xml version="1.0" encoding="UTF-8" ?>
<rss version="2.0">
<channel>
  <title>Contoh</title>
  <item>
    <title>Tanpa tanggal</title>
    <link>https://contoh.com/tanpa-tanggal</link>
    <description>Deskripsi</description>
  </item>
</channel>
</rss>
"#;

    let articles = parse_feed(xml.as_bytes(), &source()).expect("parse");
    assert_eq!(articles.len(), 1);
    assert_eq!(articles[0].published_at, None);
}

#[test]
fn url_is_normalized_for_validation() {
    let invalid = parse_feed(
        r#"
<?xml version="1.0" encoding="UTF-8" ?>
<rss version="2.0">
<channel>
  <title>Contoh</title>
  <item>
    <title>URL buruk</title>
    <link>not a url</link>
    <description>Deskripsi</description>
  </item>
</channel>
</rss>
"#
        .as_bytes(),
        &source(),
    )
    .expect("parse");
    assert_eq!(invalid.len(), 0);

    let valid = Url::parse("https://contoh.com/artikel").expect("valid url");
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" ?>
<rss version="2.0">
<channel>
  <title>Contoh</title>
  <item>
    <title>URL valid</title>
    <link>{}</link>
    <description>Deskripsi</description>
  </item>
</channel>
</rss>"#,
        valid
    );
    let articles = parse_feed(xml.as_bytes(), &source()).expect("parse");
    assert_eq!(articles.len(), 1);
}
