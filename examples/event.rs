//! A type that works in JSON, and that bincode reads wrong.

use roundtrip::check;
use serde::{Deserialize, Serialize};

#[derive(PartialEq, Serialize, Deserialize)]
struct Event {
    id: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    size: u64,
}

fn main() {
    for note in [Some("hello".to_owned()), None] {
        let event = Event {
            id: 7,
            note,
            size: 120,
        };
        println!("Note: {:?}\n{}", event.note, check(&event));
    }
}
