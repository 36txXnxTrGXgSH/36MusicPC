//! Vitesse des calculs : `cargo bench`. Les seuils sont dans `tests/epreuves.rs` et, pour les
//! images, dans les essais `gpu_` de `m36-visuals`.
#![allow(clippy::unwrap_used)]

use criterion::{Criterion, criterion_group, criterion_main};
use m36_analyse::Extractor;
use m36_analyse::map::Builder;
use m36_core::audio::export::{self, Request, Span, Target};
use m36_jeux::{Level, aim, lanes};
use std::hint::black_box;
use std::path::Path;
use std::time::Duration;

fn song(i: usize) -> f32 {
    let s = i as f32 / 48_000.0;
    let beat = s % 0.5;
    let kick = (std::f32::consts::TAU * 55.0 * beat).sin() * (-beat * 18.0).exp() * 0.7;
    kick + (std::f32::consts::TAU * 440.0 * s).sin() * 0.1
}

fn speed(c: &mut Criterion) {
    let second: Vec<[f32; 2]> = (0..48_000).map(|i| [song(i); 2]).collect();
    let mut ear = Extractor::default();
    let mut parts = second.chunks(800).cycle();
    c.bench_function("analyse d'une image", |b| {
        b.iter(|| {
            ear.push(parts.next().unwrap(), 48_000.0);
            black_box(ear.update(48_000.0, 1.0 / 60.0).energy)
        });
    });

    let track: Vec<f32> = (0..48_000 * 180).map(song).collect();
    let build = || {
        let mut b = Builder::new(48_000.0);
        track.chunks(4096).for_each(|p| b.push(p, &[]));
        b.finish(None).unwrap()
    };
    c.bench_function("carte de trois minutes", |b| b.iter(|| black_box(build().bpm)));

    let map = build();
    c.bench_function("partition Pistes, expert", |b| {
        b.iter(|| lanes::chart(&map, Level::Expert).notes.len())
    });
    c.bench_function("partition Cibles, expert", |b| b.iter(|| aim::chart(&map, Level::Expert).len()));

    let dir = tempfile::tempdir().unwrap();
    for (file, codec) in [("cbr.mp3", ""), ("h.flac", ""), ("a.m4a", ""), ("a.ogg", "")] {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/core/audio/export/essais").join(file);
        let request = Request {
            source,
            codec: codec.into(),
            bitrate: None,
            title: "essai".into(),
            span: Span { start: 0.3, end: 1.0, ..Default::default() },
            target: Target::Original,
            folder: dir.path().to_path_buf(),
        };
        c.bench_function(&format!("extrait {file}"), |b| {
            b.iter(|| std::fs::remove_file(export::export(&request).unwrap().path).unwrap());
        });
    }
}

criterion_group! {
    name = all;
    config = Criterion::default().warm_up_time(Duration::from_millis(500)).measurement_time(Duration::from_secs(2)).sample_size(20);
    targets = speed
}
criterion_main!(all);
