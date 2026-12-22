use std::path::Path;
use std::time::Duration;

use pullconflict::news::collector::connect_timeout_for;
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

#[test]
fn connect_timeout_stays_below_request_timeout() {
    assert_eq!(
        connect_timeout_for(Duration::from_secs(15)),
        Duration::from_secs(10)
    );
    assert_eq!(
        connect_timeout_for(Duration::from_secs(5)),
        Duration::from_secs(5)
    );
}
