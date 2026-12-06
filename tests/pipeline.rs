use std::io::{BufRead, BufReader, Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use plist::{Dictionary, Value};
use rusqlite::Connection;
use serde_json::Value as Json;
use tempfile::TempDir;
use zip::{ZipWriter, write::SimpleFileOptions};

const ID: &str = "APPLE_WATCH_FIXTURE_2035";

#[test]
fn migrates_existing_state_and_preserves_precedence_on_source_failure() {
    let server = FixtureServer::start();
    let directory = TempDir::new().unwrap();
    let root = directory.path();
    let state = root.join("state");
    std::fs::create_dir(&state).unwrap();
    let db = Connection::open(state.join("challenges.db")).unwrap();
    // Python schema, before Rust's outbox tables existed.
    db.execute_batch(
        include_str!("../src/schema.sql")
            .split("CREATE TABLE IF NOT EXISTS radar_notification_outbox")
            .next()
            .unwrap(),
    )
    .unwrap();
    db.execute("INSERT INTO notifications(event_key,canonical_id,event_type,sent_at) VALUES ('NEW_CHALLENGE:old','old','NEW_CHALLENGE','2026-01-01')", []).unwrap();
    write_config(root, &server.address);

    run(root, "bootstrap");
    assert_eq!(server.posts.load(Ordering::Relaxed), 0);
    let first = stored_rule(&db);
    assert_eq!(first.0, "todayExerciseValue >= 10");
    assert_eq!(first.1, 0);
    assert!(first.2);
    let all = std::fs::read_to_string(root.join("output/all.ics")).unwrap();
    let uid = all
        .lines()
        .find(|line| line.starts_with("UID:"))
        .unwrap()
        .to_owned();

    // Current's response is invalid while Legacy publishes a changed rule.
    server.scenario.store(1, Ordering::Relaxed);
    run(root, "update");
    assert_eq!(stored_rule(&db), first);
    assert_eq!(server.posts.load(Ordering::Relaxed), 0);

    // The next successful Current rule controls the business diff and notification.
    server.scenario.store(2, Ordering::Relaxed);
    run(root, "update");
    assert_eq!(
        stored_rule(&db),
        ("todayExerciseValue >= 20".to_owned(), 1, true)
    );
    assert_eq!(server.posts.load(Ordering::Relaxed), 1);
    std::fs::remove_file(root.join("output/all.ics")).unwrap();
    run(root, "update");
    assert_eq!(server.posts.load(Ordering::Relaxed), 1);
    assert!(root.join("output/all.ics").is_file());
    run(root, "generate");
    let all = std::fs::read_to_string(root.join("output/all.ics")).unwrap();
    assert!(all.lines().any(|line| line == uid));
    assert!(all.contains("SEQUENCE:1"));
    let count: i64 = db
        .query_row("SELECT count(*) FROM notifications", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 3);
}

fn stored_rule(db: &Connection) -> (String, i64, bool) {
    db.query_row(
        "SELECT predicate_raw,sequence,active FROM challenges WHERE canonical_id=?",
        [ID],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
    .unwrap()
}

fn run(root: &Path, command: &str) {
    let result = Command::new(env!("CARGO_BIN_EXE_challenge-radar"))
        .args([
            "--config-dir",
            root.to_str().unwrap(),
            "--state-dir",
            root.join("state").to_str().unwrap(),
            "--output-dir",
            root.join("output").to_str().unwrap(),
            command,
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{command} failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn write_config(root: &Path, address: &str) {
    std::fs::write(root.join("config.yaml"), format!(
        "sources:\n  current:\n    catalogUrl: http://{address}/current\n  legacy:\n    catalogUrl: http://{address}/legacy\nnotifications:\n  providers:\n    webhook:\n      enabled: true\n      url: http://{address}/webhook\n"
    )).unwrap();
    for name in [
        "challenge-names.yaml",
        "challenge-aliases.yaml",
        "workout-types.yaml",
    ] {
        std::fs::write(root.join(name), "{}\n").unwrap();
    }
}

struct FixtureServer {
    address: String,
    scenario: Arc<AtomicU8>,
    posts: Arc<AtomicUsize>,
}

impl FixtureServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let scenario = Arc::new(AtomicU8::new(0));
        let posts = Arc::new(AtomicUsize::new(0));
        let (worker_address, worker_scenario, worker_posts) =
            (address.clone(), Arc::clone(&scenario), Arc::clone(&posts));
        std::thread::spawn(move || {
            let start = Instant::now();
            while Arc::strong_count(&worker_scenario) > 1
                && start.elapsed() < Duration::from_secs(30)
            {
                match listener.accept() {
                    Ok((socket, _)) => handle(
                        socket,
                        &worker_address,
                        worker_scenario.load(Ordering::Relaxed),
                        &worker_posts,
                    ),
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(2))
                    }
                    Err(e) => panic!("fixture server failed: {e}"),
                }
            }
        });
        Self {
            address,
            scenario,
            posts,
        }
    }
}

fn handle(mut socket: TcpStream, address: &str, scenario: u8, posts: &AtomicUsize) {
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut reader = BufReader::new(&socket);
    let mut request = String::new();
    reader.read_line(&mut request).unwrap();
    let path = request.split_whitespace().nth(1).unwrap();
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        if line == "\r\n" || line.is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            if key.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap();
            }
        }
    }
    let bytes = match path {
        "/current" if scenario == 1 => b"damaged catalog".to_vec(),
        "/current" => catalog(address, scenario == 2, "current"),
        "/legacy" => catalog(address, scenario >= 1, "legacy"),
        "/current1.zip" => bundle(10),
        "/current2.zip" => bundle(20),
        "/legacy1.zip" => bundle(30),
        "/legacy2.zip" => bundle(40),
        "/webhook" => {
            let mut payload = vec![0; length];
            reader.read_exact(&mut payload).unwrap();
            let payload: Json = serde_json::from_slice(&payload).unwrap();
            assert_eq!(payload["event"], "UPDATED_CHALLENGE");
            assert_eq!(payload["canonical_id"], ID);
            posts.fetch_add(1, Ordering::Relaxed);
            Vec::new()
        }
        _ => panic!("unexpected fixture request: {path}"),
    };
    write!(
        socket,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    )
    .unwrap();
    socket.write_all(&bytes).unwrap();
}

fn catalog(address: &str, updated: bool, source: &str) -> Vec<u8> {
    let version = if updated { 2 } else { 1 };
    let payload: Dictionary = [
        ("DefinitionIdentifier", ID.to_owned()),
        ("ContentTypeIdentifier", "Definition".to_owned()),
        ("__BaseURL", format!("http://{address}/")),
        ("__RelativePath", format!("{source}{version}.zip")),
        ("_ContentVersion", version.to_string()),
        ("_Measurement", format!("sha-{version}")),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_owned(), Value::String(value)))
    .collect();
    let catalog: Dictionary = [(
        "Assets".to_owned(),
        Value::Array(vec![Value::Dictionary(payload)]),
    )]
    .into_iter()
    .collect();
    serialize(&Value::Dictionary(catalog))
}

fn bundle(minutes: u8) -> Vec<u8> {
    let fields = [
        ("identifier", Value::String(ID.to_owned())),
        ("availabilityStart", Value::String("2035-01-01".to_owned())),
        ("availabilityEnd", Value::String("2035-01-02".to_owned())),
        ("availableCountryCodes", Value::Array(Vec::new())),
        (
            "predicate",
            Value::String(format!("todayExerciseValue >= {minutes}")),
        ),
    ];
    let values: Dictionary = fields
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("AssetData/Definition.plist", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(&serialize(&Value::Dictionary(values)))
        .unwrap();
    zip.finish().unwrap().into_inner()
}

fn serialize(value: &Value) -> Vec<u8> {
    let mut bytes = Vec::new();
    plist::to_writer_xml(&mut bytes, value).unwrap();
    bytes
}
