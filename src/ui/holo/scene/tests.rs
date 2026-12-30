use super::*;

fn layout() -> Layout {
    Layout::new(1400.0, 900.0)
}

fn stack(from: i32) -> Vec<(Key, i32)> {
    (0..16).map(|i| ((1, i as u32), i - from)).collect()
}

fn entered() -> Scene {
    let mut s = Scene::new();
    let rows: Vec<_> = stack(2)
        .into_iter()
        .map(|(k, p)| {
            let r = if p == 0 {
                Rect::new(640.0, 47.0, 760.0, 853.0)
            } else {
                Rect::new(260.0, 47.0 + 80.0 * k.1 as f32, 380.0, 80.0)
            };
            (k, p, Some(r))
        })
        .collect();
    s.turn_in(vec![Rect::new(0.0, 0.0, 260.0, 900.0)], &rows);
    s
}

fn run(s: &mut Scene, ms: f32) {
    for _ in 0..(ms / 16.0) as usize {
        s.step(16.0);
    }
}

/// The first frame is the window as it was, to the pixel, so putting
/// the room up changes nothing on screen.
#[test]
fn it_starts_as_the_window_itself() {
    let mut s = entered();
    s.step(0.0);
    let l = layout();
    for (sheet, p) in s.placed(&l) {
        assert_eq!(p.rect, sheet.origin.unwrap());
        assert_eq!((p.paper, p.pose.alpha, p.pose.z), (0.0, 1.0, 0.0));
    }
    let (from, piece) = s.placed_pieces(&l)[0];
    assert_eq!((piece.rect, piece.pose.z), (from, 0.0));
    assert_eq!((s.dim(), s.split()), (0.0, 0.0));
    assert_eq!(s.ring(900.0)[2], 0.0);
}

#[test]
fn it_comes_to_rest_with_the_open_message_in_front() {
    let mut s = entered();
    run(&mut s, 2000.0);
    assert_eq!(s.phase, Phase::Rest);
    assert!(!s.moving() && s.front_settled());
    assert_eq!((s.split(), s.ring(900.0)[2], s.dim()), (0.0, 0.0, 1.0));
    let l = layout();
    let placed = s.placed(&l);
    let (front, p) = placed.last().unwrap();
    assert_eq!((front.key, p.rect, p.paper), ((1, 2), l.paper, 1.0));
    assert!(s.placed_pieces(&l).is_empty());
}

/// Only the message that is answered stays beside the reply, and the
/// others are back once that is gone.
#[test]
fn the_stack_is_out_of_sight_while_writing() {
    let mut s = entered();
    run(&mut s, 2000.0);
    let before = s.placed(&layout()).len();
    s.open_desk();
    run(&mut s, 2000.0);
    let l = s.layout(1400.0, 900.0);
    let left: Vec<_> = s.placed(&l).iter().map(|(sheet, p)| (sheet.key, p.pose.alpha)).collect();
    assert_eq!(left, [((1, 2), 1.0)]);
    s.end_desk(DeskEnd::Sent);
    run(&mut s, 2500.0);
    assert_eq!(s.placed(&layout()).len(), before);
}

#[test]
fn the_rows_set_off_one_after_the_other() {
    let mut s = entered();
    run(&mut s, 600.0);
    let come = |id: u32| s.sheets.iter().find(|x| x.key.1 == id).unwrap().arrived;
    assert!(come(3) > come(4) && come(4) > come(5) && come(5) > come(8));
}

#[test]
fn a_step_deeper_brings_the_next_one_forward() {
    let mut s = entered();
    run(&mut s, 2000.0);
    s.set_stack(&stack(3));
    assert!(s.moving() && !s.front_settled());
    run(&mut s, 1200.0);
    assert!(s.front_settled() && !s.moving());
    assert_eq!(s.placed(&layout()).last().unwrap().0.key, (1, 3));
}

/// Nobody looks: the place slows down and stops, for good, and once someone
/// does it gathers speed more slowly than it lost it, without a jump.
#[test]
fn a_place_unwatched_comes_to_rest_and_slowly_back_to_life() {
    let mut s = entered();
    s.stand_in(Place::Meadow);
    let secs = |s: &mut Scene, on: bool, frames: usize| -> Vec<f32> {
        (0..frames)
            .map(|_| {
                let was = s.time;
                s.drift(on, 10.0);
                (s.time - was) as f32 / 0.01
            })
            .collect()
    };
    let smooth = |speeds: &[f32]| speeds.windows(2).all(|w| (w[1] - w[0]).abs() < 0.02);
    // On the way in it does not dawdle.
    assert!(secs(&mut s, true, 170).last().unwrap() > &0.99);
    s.doze(false);
    let down = secs(&mut s, false, 170);
    assert!(smooth(&down) && down[0] > 0.98 && down[169] == 0.0);
    assert!(!s.drift(false, 10.0));
    let up = secs(&mut s, true, 460);
    assert!(smooth(&up) && up[0] < 0.01 && up[100] < 0.2 && up[459] > 0.99, "{} {}", up[100], up[459]);
    // Out of sight it stops at once, and starts from nothing all the same.
    s.doze(true);
    assert!(!s.drift(false, 10.0));
    assert!(secs(&mut s, true, 100)[99] < 0.2);
}

/// Only space is flown through, and that gathers speed and loses it without
/// a jolt, however the keys come.
#[test]
fn the_flight_is_smooth() {
    let mut s = entered();
    run(&mut s, 2000.0);
    s.stand_in(Place::Meadow);
    s.set_stack(&stack(3));
    s.drift(true, 8.0);
    assert!(!s.flying() && s.rush() == 0.0);

    // Nor is space, but for the stack.
    s.stand_in(Place::Space);
    s.flies = false;
    s.set_stack(&stack(4));
    s.drift(true, 8.0);
    assert!(!s.flying() && s.rush() == 0.0);
    s.flies = true;
    s.set_stack(&stack(3));
    run(&mut s, 4000.0);
    (0..500).for_each(|_| _ = s.drift(true, 8.0));

    let (mut at, mut speed, mut top) = (s.travel, 0.0, 0.0_f32);
    let (mut frames, mut open) = (0, 3);
    for frame in 0..1200 {
        // One, then a key held down, and part of the way back.
        match frame {
            0 | 300..=440 if frame % 20 == 0 => {
                open += 1;
                s.set_stack(&stack(open));
            }
            600 => s.set_stack(&stack(open - 1)),
            _ => {}
        }
        run(&mut s, 16.0);
        s.drift(true, 8.0);
        let now = (s.travel - at) / 0.008;
        assert!((now - speed).abs() < 0.35, "frame {frame}: {speed} to {now}");
        (at, speed, top) = (s.travel, now, top.max(now));
        frames += i32::from(s.flying());
    }
    assert!((2.0..7.0).contains(&top), "{top}");
    assert!(!s.flying() && frames < 1000);
    assert_eq!((s.surge(), s.split()), (0.0, 0.0));
}

/// Another folder: the old stack falls away, the new one cascades in.
#[test]
fn another_list_replaces_the_stack() {
    let mut s = entered();
    run(&mut s, 2000.0);
    let other: Vec<(Key, i32)> = (0..6).map(|i| ((2, i as u32), i)).collect();
    s.set_stack(&other);
    run(&mut s, 200.0);
    let come = |id: u32| s.sheets.iter().find(|x| x.key == (2, id)).unwrap().arrived;
    assert!(come(0) > come(1) && come(1) > come(2));
    run(&mut s, 2000.0);
    assert_eq!(s.sheets.len(), 6);
    assert!(s.front_settled() && !s.moving());
}

#[test]
fn it_goes_back_to_where_the_rows_are_now() {
    let mut s = entered();
    run(&mut s, 2000.0);
    let to = Rect::new(640.0, 47.0, 700.0, 800.0);
    s.turn_out(vec![], &[((1, 2), Some(to))]);
    run(&mut s, 990.0);
    assert_eq!(s.phase, Phase::Out);
    run(&mut s, 200.0);
    assert_eq!(s.phase, Phase::Gone);
    let l = layout();
    let front = s.sheets.iter().find(|x| x.key == (1, 2)).unwrap().place(&l);
    assert_eq!((front.rect, front.paper), (to, 0.0));
}

#[test]
fn a_click_finds_the_sheet_it_is_on() {
    let mut s = entered();
    run(&mut s, 2000.0);
    let l = layout();
    let c = l.paper;
    assert_eq!(s.pick(&l, c.x + 50.0, c.y + 50.0), Some((1, 2)));
    // Just above the front sheet shows the top of the next.
    assert_eq!(s.pick(&l, 700.0, c.y - 4.0), Some((1, 3)));
    assert_eq!(s.pick(&l, 3.0, 890.0), None);
}

#[test]
fn without_motion_it_is_all_there_at_once() {
    let mut s = entered();
    s.finish();
    assert!(s.front_settled() && !s.moving());
    s.set_stack(&stack(5));
    s.finish();
    assert_eq!(s.placed(&layout()).last().unwrap().0.key, (1, 5));
}

#[test]
fn a_message_is_written_beside_and_sent_off() {
    let mut s = entered();
    run(&mut s, 2000.0);
    s.open_desk();
    assert!(!s.desk_ready());
    run(&mut s, 2000.0);
    assert!(s.desk_ready() && !s.moving());
    let l = s.layout(1400.0, 900.0);
    assert_eq!(s.placed_desk(&l).unwrap().rect, l.desk);
    s.end_desk(DeskEnd::Sent);
    run(&mut s, 3000.0);
    assert!(s.placed_desk(&l).is_none() && !s.moving());
    assert_eq!(s.aside(), 0.0);
    assert_eq!(s.layout(1400.0, 900.0).paper, layout().paper);
}

#[test]
fn one_sheet_is_up_at_a_time() {
    let mut s = entered();
    let front = s.front().unwrap();
    let other = s.sheets.iter().find(|x| x.key != front && x.slot > 0.5).unwrap().key;
    for (over, up) in [(Some(other), 1), (Some(front), 0), (None, 0)] {
        while s.raise(over, 16.0) {}
        assert_eq!(s.sheets.iter().filter(|x| x.raised > 0.0).count(), up);
    }
}

/// Off, the room comes to a stop, so that nothing is drawn at rest.
#[test]
fn the_room_moves_only_when_it_may() {
    let mut s = entered();
    s.stand_in(Place::Meadow);
    for _ in 0..200 {
        assert!(s.drift(true, 16.0));
    }
    let at = s.time();
    assert!(at > 0.0 && at < 1.0);
    s.turn_to(Place::Plain, (0.5, 0.0), false);
    assert_eq!(s.places(), (Place::Meadow, Place::Plain));
    assert!(s.turning());
    for _ in 0..200 {
        s.drift(true, 16.0);
    }
    assert!(!s.drift(true, 16.0) && !s.turning());
    assert_eq!(s.wave(&layout()), None);
}

/// Nothing of the new place shows at the start, and at the end there is
/// nothing left to see of the wave.
#[test]
fn the_wave_crosses_the_whole_window() {
    let l = layout();
    let mut s = entered();
    s.stand_in(Place::Space);
    s.turn_to(Place::Meadow, (0.2, 0.1), false);
    let start = s.wave(&l).unwrap();
    assert!(start.front < -0.1);
    assert_eq!(start.air(start.from.0, start.from.1), 0.0);
    let mut last = start;
    let mut frames = 0;
    while let Some(wave) = s.wave(&l) {
        assert!(wave.front >= last.front);
        last = wave;
        s.drift(true, 8.0);
        frames += 1;
    }
    assert!(last.front > 1.5);
    assert!([(0.0, 0.0), (l.width, l.height)].iter().all(|c| last.air(c.0, c.1) == 1.0));

    s.turn_to(Place::Space, (0.5, 0.0), false);
    s.hurry();
    let mut quick = 0;
    while s.turning() {
        s.drift(true, 8.0);
        quick += 1;
    }
    assert!(quick * 2 < frames);
}

/// Pointed at, a sheet shows its heading above the one before it, wherever
/// in the stack it is, and the others stay in reach.
#[test]
fn the_sheet_pointed_at_shows_its_heading() {
    for (w, h) in [(1400.0, 900.0), (1920.0, 1080.0), (420.0, 800.0), (900.0, 560.0)] {
        let l = Layout::new(w, h);
        for id in 3..13 {
            let mut s = entered();
            run(&mut s, 2000.0);
            let slot = s.sheets.iter().find(|x| x.key.1 == id).unwrap().slot;
            let y = l.top_at(slot) + 1.0;
            assert_eq!(s.pick(&l, w / 2.0, y), Some((1, id)), "{w}x{h}");
            for _ in 0..40 {
                s.raise(Some((1, id)), 16.0);
                // The pointer does not lose it on its way up.
                assert_eq!(s.pick(&l, w / 2.0, y), Some((1, id)), "{w}x{h} sheet {id}");
            }
            let placed = s.placed(&l);
            let tops: Vec<(u32, f32)> = placed.iter().map(|(x, p)| (x.key.1, l.project_rect(&p.rect, p.pose.z).y)).collect();
            let top = |id: u32| tops.iter().find(|t| t.0 == id).map(|t| t.1);
            let shows = top(id - 1).unwrap() - top(id).unwrap();
            assert!((shows - super::lift::heading(&l, slot).shows).abs() < 0.5);
            assert!(shows > if h > 700.0 { 20.0 } else { 14.0 }, "{w}x{h} sheet {id}: {shows}");
            assert!(tops.iter().all(|t| t.1 >= 5.9));
            let (_, p) = placed.iter().find(|(x, _)| x.key.1 == id).unwrap();
            assert_eq!((p.pose.fog, p.pose.blur, p.pose.alpha), (0.0, 0.0, 1.0));
        }
    }
}

/// Moving up from one sheet to the next behind it, the pointer is on one of
/// the two throughout.
#[test]
fn the_pointer_passes_from_sheet_to_sheet() {
    let l = layout();
    let mut s = entered();
    run(&mut s, 2000.0);
    for _ in 0..40 {
        s.raise(Some((1, 5)), 16.0);
    }
    let front = s.placed(&l).iter().find(|(x, _)| x.key.1 == 5).map(|(_, p)| l.project_rect(&p.rect, p.pose.z).y);
    let y = front.unwrap() - 2.0;
    assert_eq!(s.pick(&l, 700.0, y), Some((1, 6)));
    for _ in 0..60 {
        s.raise(Some((1, 6)), 16.0);
        assert_eq!(s.pick(&l, 700.0, y), Some((1, 6)));
    }
}

#[test]
fn the_way_in_and_the_way_out_can_be_slow() {
    let ways = |slowly: bool| {
        let mut s = entered();
        s.slowly = slowly;
        let run = |s: &mut Scene, way: Phase| {
            let mut frames = 0_i32;
            while s.phase == way {
                s.step(16.0 * s.pace());
                frames += 1;
            }
            frames
        };
        let way_in = run(&mut s, Phase::In);
        assert_eq!((s.phase, s.pace()), (Phase::Rest, 1.0));
        s.turn_out(Vec::new(), &[]);
        (way_in, run(&mut s, Phase::Out))
    };
    let (quick, slow) = (ways(false), ways(true));
    assert!((slow.0 - 4 * quick.0).abs() <= 4 && (slow.1 - 4 * quick.1).abs() <= 4, "{slow:?} {quick:?}");
}

fn relaxing(s: &mut Scene, ms: f32) {
    for _ in 0..(ms / 16.0) as usize {
        s.calm.step(&mut s.sheets, 16.0, false);
    }
}

/// Left alone, the near sheets go one after the other, the front one first,
/// and none is left. Touched, they are back much sooner, wherever they were.
#[test]
fn left_alone_the_stack_sinks_away_and_comes_back() {
    let mut s = entered();
    run(&mut s, 2000.0);
    let l = layout();
    let before: Vec<Placed> = s.placed(&l).into_iter().map(|(_, p)| p).collect();
    s.calm.set(true);
    assert!(!s.front_settled());
    relaxing(&mut s, 1500.0);
    let mut by_slot: Vec<(f32, f32)> = s.sheets.iter().filter(|s| s.slot >= 0.0).map(|s| (s.slot, s.away)).collect();
    by_slot.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (near, far): (Vec<_>, Vec<_>) = by_slot.into_iter().partition(|s| s.0 < 3.5);
    assert!(near[0].1 > 0.3 && near.windows(2).all(|w| w[0].1 > w[1].1), "{near:?}");
    // Those far back are not uncovered by the ones that fall.
    assert!(!far.is_empty() && far.iter().all(|f| f.1 >= near[0].1), "{far:?}");
    relaxing(&mut s, 5000.0);
    assert!(s.placed(&l).is_empty());
    assert!(!s.calm.step(&mut s.sheets, 16.0, false), "nothing moves then");

    // One that comes in meanwhile is not seen either.
    s.set_stack(&stack(3));
    run(&mut s, 2000.0);
    assert!(s.placed(&l).is_empty());
    s.set_stack(&stack(2));
    run(&mut s, 2000.0);

    s.calm.set(false);
    relaxing(&mut s, 600.0);
    assert!(s.front_settled());
    relaxing(&mut s, 600.0);
    let after: Vec<Placed> = s.placed(&l).into_iter().map(|(_, p)| p).collect();
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().zip(&after) {
        assert!((a.rect.y - b.rect.y).abs() < 0.01 && (a.pose.z - b.pose.z).abs() < 0.1 && a.pose.alpha == b.pose.alpha);
    }
}

/// Touched halfway, nothing jumps.
#[test]
fn it_turns_back_from_where_it_is() {
    let mut s = entered();
    run(&mut s, 2000.0);
    let l = layout();
    s.calm.set(true);
    relaxing(&mut s, 1200.0);
    let front = |s: &Scene| s.placed(&l).last().map(|(_, p)| (p.rect.y, p.pose.alpha)).unwrap();
    let was = front(&s);
    s.calm.set(false);
    s.calm.step(&mut s.sheets, 16.0, false);
    let now = front(&s);
    assert!((was.0 - now.0).abs() < 20.0 && now.1 >= was.1, "{was:?} {now:?}");
}

/// The wall's tiles all go and all come back.
#[test]
fn the_wall_sinks_away_too() {
    let mut calm = Calm::default();
    calm.set(true);
    assert!((0..60).all(|i| calm.tile(Some(i), 4) == 0.0));
    for _ in 0..300 {
        calm.step(&mut [], 16.0, false);
    }
    assert!((0..60).all(|i| calm.tile(Some(i), 4) == 1.0) && calm.tile(None, 1) == 1.0);
    calm.set(false);
    calm.step(&mut [], 16.0, true);
    assert!((0..60).all(|i| calm.tile(Some(i), 4) == 0.0));
}
