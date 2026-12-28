use super::*;
use crate::engine::bench::Card;
use m36_jeux::Level;
use m36_jeux::glide;
use route::tests::song;

fn scene<'a>(
    route: &'a Route,
    run: &'a Run,
    ship: &'a Ship,
    ms: f64,
    trip: &'a Trip,
    craft: Craft,
) -> Scene<'a> {
    Scene {
        route,
        run,
        ship,
        ms,
        trip,
        craft,
        paint: egui::Color32::from_rgb(255, 90, 60),
        music: [0.6, 0.5, 0.4, 0.5],
        time: ms as f32 / 1000.0,
        bursts: &[],
        wide: false,
        pixels: 1920.0 * 1080.0,
        rich: true,
    }
}

fn played(map: &m36_analyse::TrackMap, ms: f64) -> (Run, Ship) {
    let mut run = Run::new(glide::chart(map, Level::Normal, Rules::Match), Rules::Match);
    let mut ship = Ship::default();
    let mut t = 0.0;
    while t < ms {
        t += 16.0;
        ship.point(f32::from(run.advice(t, ship.x)));
        ship.step(0.016);
        run.advance(t, ship.x);
    }
    (run, ship)
}

#[test]
fn the_shader_is_valid() {
    crate::gpu::validate(source()).unwrap();
}

#[test]
fn every_place_and_craft_stays_light() {
    let map = song();
    let route = Route::new(&map, 1.0, false);
    let (run, ship) = played(&map, 70_000.0);
    for place in Place::ALL {
        let trip = Trip::fixed(place, 1);
        for craft in Craft::ALL {
            let s = Shot::new(&scene(&route, &run, &ship, 70_000.0, &trip, craft), [1360.0, 820.0]);
            assert!(s.solid.len() < 3000 && s.light.len() < 400, "{place:?} : {}", s.solid.len());
            let sorted = |v: &[(Form, Piece)]| v.is_sorted_by_key(|p| p.0);
            assert!(sorted(&s.solid) && sorted(&s.light));
        }
    }
}

#[test]
fn the_ship_is_on_screen_and_the_right_lane_is_on_the_right() {
    let map = song();
    let route = Route::new(&map, 1.0, false);
    let (run, mut ship) = played(&map, 40_000.0);
    let (mut last, trip) = (f32::MIN, Trip::fixed(Place::Neon, 1));
    for lane in 0..3 {
        (ship.x, ship.aim) = (lane as f32, lane as f32);
        let s = Shot::new(&scene(&route, &run, &ship, 40_000.0, &trip, Craft::Arrow), [1360.0, 820.0]);
        let p = route.pose(40_000.0);
        let at = p.at + p.right * side(ship.x);
        let clip = glam::Mat4::from_cols_array_2d(&s.globals.view) * at.extend(1.0);
        let (x, y) = (clip.x / clip.w, clip.y / clip.w);
        assert!(x > last && x.abs() < 0.6 && (-0.8..0.1).contains(&y), "voie {lane} : {x} {y}");
        last = x;
    }
}

/// `cargo test -p m36-visuals --release gpu_glisse -- --ignored --nocapture`
#[test]
#[ignore = "utilise la carte graphique"]
fn gpu_glisse() {
    let size = [1360u32, 820];
    let mut card = Card::new(size);
    let map = song();
    let route = Route::new(&map, 1.0, false);
    let at = std::time::Instant::now();
    let mut r = Renderer::new(&card.device, crate::engine::bench::FORMAT);
    println!("construction : {:.0} ms", at.elapsed().as_secs_f32() * 1000.0);
    let out = std::env::var("SORTIE").ok().map(std::path::PathBuf::from);
    let bursts = [Burst { lane: 1, color: 3, count: 5, age: 0.25 }];
    let mut worst = 0.0f32;
    for (i, place) in Place::ALL.into_iter().skip(1).enumerate() {
        let (craft, trip) = (Craft::ALL[i % 6], Trip::fixed(place, 1));
        for ms in [24_000.0, 76_000.0] {
            let (run, ship) = played(&map, ms);
            let mut s = scene(&route, &run, &ship, ms, &trip, craft);
            if ms > 50_000.0 {
                (s.bursts, s.wide) = (&bursts, i % 2 == 0);
            }
            let at = std::time::Instant::now();
            let shot = Shot::new(&s, size.map(|v| v as f32));
            let cpu = at.elapsed().as_secs_f32() * 1000.0;
            let mut spent = 0.0;
            for _ in 0..6 {
                let at = std::time::Instant::now();
                card.run(|device, queue, encoder, view| {
                    r.render(device, queue, encoder, &shot);
                    r.present(&mut crate::gpu::pass(encoder, view, None, None));
                });
                spent = at.elapsed().as_secs_f32() * 1000.0;
            }
            worst = worst.max(spent);
            println!(
                "{place:?} {ms} : préparé en {cpu:.2} ms, dessiné en {spent:.2} ms, {} pièces, {} lueurs",
                shot.solid.len(),
                shot.light.len()
            );
            let spread: std::collections::HashSet<_> = card.pixels().into_iter().collect();
            assert!(spread.len() > 2000, "{place:?} : image vide");
            if let Some(d) = &out {
                card.save(&d.join(format!("{place:?}-{}.png", ms as u32 / 1000)));
            }
        }
    }
    // Le voyage : une image toutes les deux secondes et demie.
    let trip = Trip::new(Place::Auto, &map, &route);
    for i in 0..48 {
        let ms = 4000.0 + f64::from(i) * 2500.0;
        let (run, ship) = played(&map, ms);
        let shot = Shot::new(&scene(&route, &run, &ship, ms, &trip, Craft::Arrow), size.map(|v| v as f32));
        let at = std::time::Instant::now();
        card.run(|device, queue, encoder, view| {
            r.render(device, queue, encoder, &shot);
            r.present(&mut crate::gpu::pass(encoder, view, None, None));
        });
        worst = worst.max(at.elapsed().as_secs_f32() * 1000.0);
        if let Some(d) = &out {
            card.save(&d.join(format!("t{i:02}.png")));
        }
    }
    // Chaque véhicule de près, pour l'œil.
    let trip = Trip::fixed(Place::Neon, 1);
    for craft in Craft::ALL {
        let (run, ship) = played(&map, 24_000.0);
        let mut shot = Shot::new(&scene(&route, &run, &ship, 24_000.0, &trip, craft), [1360.0, 820.0]);
        let p = route.pose(24_000.0);
        let to = p.at + p.right * side(ship.x) + p.up * 0.9;
        let eye = to - p.ahead * 4.2 + p.up * 2.2 + p.right * 3.0;
        let v =
            proj::directx::perspective(0.75, 1360.0 / 820.0, 0.1, 1600.0) * view::look_at_mat4(eye, to, p.up);
        (shot.globals.view, shot.globals.eye) = (v.to_cols_array_2d(), eye.extend(24.0).into());
        card.run(|device, queue, encoder, view| {
            r.render(device, queue, encoder, &shot);
            r.present(&mut crate::gpu::pass(encoder, view, None, None));
        });
        if let Some(d) = &out {
            card.save(&d.join(format!("v_{craft:?}.png")));
        }
    }
    assert!(worst < 12.0, "{worst} ms");
}
