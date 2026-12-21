use std::collections::HashMap;

use pullconflict::config::Config;

fn vars(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

#[test]
fn defaults_apply_with_token_only() {
    let config = Config::from_map(vars(&[("DISCORD_TOKEN", "abc")])).expect("config");

    assert_eq!(config.database_url, "sqlite://data/pullconflict.db");
    assert_eq!(config.poll_interval.as_millis(), 3_600_000);
    assert_eq!(config.max_posts_per_cycle, 5);
    assert_eq!(config.max_article_age_hours, 72);
    assert_eq!(config.http_timeout.as_secs(), 15);
    assert_eq!(config.max_concurrent_feeds, 5);
}

#[test]
fn missing_token_is_explained_in_indonesian() {
    let error = Config::from_map(HashMap::new()).expect_err("must fail");

    assert!(error.to_string().contains("DISCORD_TOKEN"));
    assert!(error.to_string().contains("wajib diisi"));
}

#[test]
fn invalid_max_posts_is_rejected() {
    let error = Config::from_map(vars(&[
        ("DISCORD_TOKEN", "abc"),
        ("MAX_POSTS_PER_CYCLE", "lima"),
    ]))
    .expect_err("must fail");

    assert!(error.to_string().contains("MAX_POSTS_PER_CYCLE"));
}

#[test]
fn poll_interval_is_milliseconds() {
    let config = Config::from_map(vars(&[
        ("DISCORD_TOKEN", "abc"),
        ("POLL_INTERVAL", "120000"),
    ]))
    .expect("config");

    assert_eq!(config.poll_interval.as_secs(), 120);
}
