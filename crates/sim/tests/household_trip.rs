use sim::{
    city::City,
    district::{Place, Plan, Task},
    forces::Forces,
    geom::P2,
    save::{from_bytes, to_bytes},
    survival::{SimInput, WorldSim},
    walk::Ground,
};
struct Run {
    s: WorldSim,
    c: City,
    g: Ground,
    f: Forces,
    t: u32,
}
impl Run {
    fn step(&mut self, mut op: SimInput) {
        op.clock_running = true;
        self.s.tick(&self.c, &self.g, &self.f, &op, 0.0625);
        self.t += 1;
        assert!(!self.s.dead);
    }
    fn walk(&mut self, p: P2, eps: f32) {
        let mut stuck = 0;
        for _ in 0..260 {
            let a = self.s.player_at;
            if p.dist(a) <= eps {
                return;
            }
            self.step(SimInput {
                wish_move: p.sub(a).norm(),
                ..Default::default()
            });
            if a.dist(self.s.player_at) < 0.012 {
                stuck += 1
            } else {
                stuck = 0
            }
            if stuck > 6 {
                break;
            }
        }
        panic!(
            "blocked {:?} -> {:?}, room {:?}, {}",
            self.s.player_at, p, self.s.active_interior, self.s.prompt
        )
    }
    fn route(&mut self, goal: P2) {
        use std::collections::{HashMap, VecDeque};
        let start = self.s.player_at;
        let mut q = VecDeque::from([(0, 0)]);
        let mut prev = HashMap::from([((0, 0), (0, 0))]);
        let at = |(x, y): (i32, i32)| start.add(P2::new(0.65 * x as f32, 0.65 * y as f32));
        let mut path = vec![];
        while let Some((x, y)) = q.pop_front() {
            if at((x, y)).dist(goal) < 0.72 {
                let mut key = (x, y);
                while key != (0, 0) {
                    path.push(at(key));
                    key = prev[&key];
                }
                break;
            }
            for (dx, dy) in [
                (0, 1),
                (1, 0),
                (0, -1),
                (-1, 0),
                (1, 1),
                (-1, -1),
                (-1, 1),
                (1, -1),
            ] {
                let k = (x + dx, y + dy);
                if prev.contains_key(&k)
                    || at(k).dist(start) > 115.
                    || !self.g.free(
                        at(k),
                        if self.s.errands().bike.riding {
                            0.98
                        } else {
                            0.69
                        },
                    )
                {
                    continue;
                }
                prev.insert(k, (x, y));
                q.push_back(k);
            }
        }
        assert!(!path.is_empty(), "route to {goal:?}");
        if self.s.errands().bike.riding {
            while !path.is_empty() {
                let start = self.s.player_at;
                let k = path
                    .iter()
                    .position(|&p| {
                        let n = (start.dist(p) / 0.22).ceil() as usize;
                        (1..=n).all(|i| self.g.free(start.lerp(p, i as f32 / n as f32), 0.945))
                    })
                    .unwrap_or(path.len() - 1);
                let target = path[k];
                path.truncate(k);
                println!("ride {:?} -> {:?}", start, target);
                for _ in 0..110 {
                    let a = self.s.player_at;
                    if target.dist(a) < 0.43 {
                        break;
                    }
                    let brake = self.s.errands().bike.speed.powi(2) / 36.;
                    self.step(SimInput {
                        wish_move: if target.dist(a) < brake + 0.28 {
                            P2::default()
                        } else {
                            target.sub(a).norm()
                        },
                        ..Default::default()
                    });
                }
                for _ in 0..6 {
                    self.step(Default::default())
                }
                assert!(
                    target.dist(self.s.player_at) < 0.75,
                    "at {:?}",
                    self.s.player_at
                );
            }
            assert!(self.s.player_at.dist(goal) < 1.32);
            return;
        }
        for p in path.into_iter().rev() {
            self.walk(p, 0.24);
        }
        self.walk(goal, 0.35);
    }
    fn action(&mut self, place: Place, task: Task) {
        let before = self.s.errands().completed;
        self.step(SimInput {
            errand: Some(Plan { place, task }),
            ..Default::default()
        });
        for _ in 0..25 {
            self.step(Default::default());
            if self.s.errands().completed > before {
                break;
            }
        }
        println!(
            "{} {:?} {:?} bag {:?} load {:?} floor {}",
            self.t,
            place,
            task,
            self.s.basket(),
            self.s.errands().bike.stock,
            self.s.player_floor
        );
        assert_eq!(
            self.s.errands().completed,
            before + 1,
            "{} {:?} {:?}",
            self.s.prompt,
            self.s.player_at,
            self.s
                .errands_here()
                .iter()
                .map(|p| &p.name)
                .collect::<Vec<_>>()
        );
    }
    fn enter(&mut self, i: usize) {
        let d = self.s.interiors[i].front_door.clone();
        self.walk(d.outside, 0.36);
        self.step(SimInput {
            interact_just_pressed: true,
            ..Default::default()
        });
        if self.s.active_interior != Some(i) {
            self.walk(d.inside, 0.32)
        }
        assert_eq!(self.s.active_interior, Some(i));
        println!("{} enter {} at {:?}", self.t, i, self.s.player_at);
    }
}
#[test]
fn new_game_to_shop_to_stove_without_warping() {
    let (c, _) = sim::load_heihe().unwrap();
    let s = WorldSim::with_seed(&c, 41);
    let g = Ground::new_with_interiors(&c, &s.interiors);
    let f = Forces::from_json(
        &std::fs::read_to_string(sim::data_dir().join("russia/forces.json")).unwrap(),
    )
    .unwrap();
    let mut run = Run { s, c, g, f, t: 0 };
    // Nearest street shop north of the home block in the shipped Heihe layout.
    let shop = 358;
    let home = run.s.home_index().unwrap();
    let r = run.s.interiors[shop].clone();
    let h = run.s.interiors[home].clone();
    println!(
        "start {:?} {:0.2}h home {home} {:?} shop {shop} {:?}",
        run.s.player_at, run.s.hour, h.front_door.outside, r.front_door.outside
    );
    run.route(r.front_door.outside);
    run.action(Place::Bicycle, Task::Unfold);
    run.enter(shop);
    let l = &r.loots[0];
    run.walk(l.at, 1.31);
    let shelf = Place::Shelf(shop, 0, l.id);
    run.step(SimInput {
        errand: Some(Plan {
            place: shelf,
            task: Task::Sort,
        }),
        ..Default::default()
    });
    assert!(run.s.errands().job.is_some());
    run.step(SimInput {
        wish_move: r.u,
        ..Default::default()
    });
    assert!(run.s.errands().job.is_none() && !run.s.interiors[shop].loots[0].searched);
    run.action(shelf, Task::Sort);
    let kept = run.s.district.shelf(shelf).unwrap();
    println!("shelf {:?}", kept);
    assert!(kept[0] > 0);
    let item = 0;
    run.action(shelf, Task::Take(item));
    run.walk(r.front_door.inside, 0.23);
    run.walk(r.front_door.outside, 0.28);
    assert!(run.s.active_interior.is_none());
    run.action(Place::Bicycle, Task::Store(item));
    run.action(Place::Bicycle, Task::Ride);
    run.route(h.front_door.outside);
    run.action(Place::Bicycle, Task::Park);
    run.action(Place::Bicycle, Task::Take(item));

    run.enter(home);
    let inner = h.inner_door.as_ref().unwrap();
    run.walk(inner.at.add(h.v.mul(0.8)), 0.24);
    run.walk(h.locker_at.unwrap(), 1.25);
    run.action(Place::Cupboard(home), Task::Store(item));
    run.walk(h.stove_at.unwrap(), 1.46);
    let fuel = run.s.interiors[home].stove_fuel_s;
    run.step(SimInput {
        fortify_or_stove: true,
        ..Default::default()
    });
    if run.s.interiors[home].stove_fuel_s == fuel {
        assert!(run.s.inv.wood > 0 && run.s.interiors[home].furniture < h.furniture);
        run.step(SimInput {
            fortify_or_stove: true,
            ..Default::default()
        });
    }
    println!(
        "stove {} -> {} {}",
        fuel, run.s.interiors[home].stove_fuel_s, run.s.prompt
    );
    assert!(run.s.interiors[home].stove_fuel_s > fuel);
    let data = to_bytes(&run.s).unwrap();
    let back = from_bytes(&data).unwrap();
    assert_eq!(back.basket(), run.s.basket());
    assert_eq!(back.district.shelf(shelf), run.s.district.shelf(shelf));
    assert_eq!(back.errands().bike.at, run.s.errands().bike.at);
    assert_eq!(back.interiors[home].stash.food, h.stash.food + 1);
    assert_eq!(
        back.interiors[home].stove_fuel_s,
        run.s.interiors[home].stove_fuel_s
    );
    assert_eq!(back.district.shelf(shelf).unwrap()[0] + 1, kept[0]);
    assert_eq!(back.errands().bike.stock, [0; 4]);
    assert_eq!(back.errands().completed, 8);
    println!(
        "TRIP OK {} ticks {:0.4}h {} bytes",
        run.t,
        run.s.hour,
        data.len()
    );
}
