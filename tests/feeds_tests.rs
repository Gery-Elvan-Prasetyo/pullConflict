use std::path::Path;

use pullconflict::sources::registry::load;

#[test]
fn loads_project_feeds_file() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("config/feeds.toml");
    let feeds = load(&path).expect("config/feeds.toml harus bisa dibaca");
    assert_eq!(feeds.len(), 3);
    assert!(feeds.iter().any(|feed| feed.name == "Hacker News"));
    assert!(feeds.iter().any(|feed| feed.name == "GitHub Blog"));
    assert!(feeds.iter().any(|feed| feed.name == "DEV Community"));
}
