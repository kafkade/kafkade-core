//! SC-008 (spec 008): scanning 1 GiB of made-up files finishes in under a minute. Ignored unless asked for, and run
//! alone in CI:
//!
//! ```text
//! cargo test --locked -p kafkade-testkit --test large -- --ignored --show-output
//! ```

use kafkade_testkit::scan::{Pattern, Scan};
use std::fs;
use std::io::Write;
use std::time::{Duration, Instant};

const MARKER: &str = "KTKMARK7Q2X9ZZ";
const FILES: usize = 16;
const FILE_SIZE: usize = 64 << 20;

/// Made-up bytes from xorshift, so the search has no long runs of one byte to skip over.
fn filler(seed: u64, out: &mut [u8]) {
    let mut x = seed | 1;
    for chunk in out.chunks_mut(8) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let bytes = x.to_le_bytes();
        chunk.copy_from_slice(&bytes[..chunk.len()]);
    }
}

#[test]
#[ignore = "writes 1 GiB; run alone"]
fn a_gibibyte_is_scanned_in_under_a_minute() {
    let dir = std::env::temp_dir().join(format!("kafkade-testkit-large-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let mut piece = vec![0u8; 8 << 20];
    for i in 0..FILES {
        let mut file = fs::File::create(dir.join(format!("part-{i:02}.bin"))).unwrap();
        for j in 0..FILE_SIZE / piece.len() {
            filler((i * 1000 + j) as u64 + 1, &mut piece);
            file.write_all(&piece).unwrap();
        }
    }
    // One marker, at the very end of the last file.
    let mut last = fs::OpenOptions::new()
        .append(true)
        .open(dir.join(format!("part-{:02}.bin", FILES - 1)))
        .unwrap();
    last.write_all(MARKER.as_bytes()).unwrap();
    drop(last);

    let start = Instant::now();
    let report = Scan::new()
        .marker(MARKER)
        .secret(&[7u8; 32])
        .root(&dir)
        .run()
        .unwrap();
    let took = start.elapsed();
    let _ = fs::remove_dir_all(&dir);

    let read = report.roots()[0].bytes;
    println!(
        "scanned {:.2} GiB in {:.1} s",
        read as f64 / f64::from(1u32 << 30),
        took.as_secs_f64()
    );
    assert!(read >= 1 << 30, "read only {read} bytes");
    let found: Vec<Pattern> = report.findings().iter().map(|f| f.pattern).collect();
    assert_eq!(found, [Pattern::Marker(1)], "{report}");
    assert!(took < Duration::from_secs(60), "took {took:?}");
}
