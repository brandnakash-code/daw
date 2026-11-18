//! Integration tests

use daw::audio::source::Oscillator;
use daw::audio::track::EngineResponseInner;
use daw::audio::{AudioEngine, Track};

use std::thread::sleep;
use std::time::Duration;

#[test]
fn test_audio() {
    let mut responses = Vec::new();
    let mut engine = AudioEngine::build(u16::MAX as usize).expect("Failed to construct engine");
    engine
        .send_track(Track::from(Oscillator::new(440.0, engine.sample_rate())))
        .expect("Failed to add track");
    engine.run().expect("Failed to start stream");

    while responses.is_empty() {
        engine.receieve_responses(&mut responses);
    }

    println!("Got handle!");
    let EngineResponseInner::TrackAdded(handle) = responses[0].response() else {
        panic!("Invariant!");
    };
    let handle = *handle;

    sleep(Duration::from_secs(5));
    engine
        .set_frequency(handle, 880.0)
        .expect("Failed to send message");
    println!("Set frequency to 880.0!");

    sleep(Duration::from_secs(2));
    engine
        .set_track_volume(handle, 2.0)
        .expect("Failed to set volume");
    println!("Doubled volume!");

    sleep(Duration::from_secs(3));
}
