//! Persistent, host-authoritative household errands. Positions and quantities
//! always come from the world. A client can only request a particular action.
use crate::{
    clock,
    geom::P2,
    interior::{Interior, RoomLoot},
    survival::{SimInput, WorldSim},
    walk::Ground,
};
use serde::{Deserialize, Serialize};
pub const GOODS: [&str; 4] = ["口粮", "饮水", "煤", "绷带"];
pub type Stock = [u32; 4];
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Place {
    Shelf(usize, u8, u32),
    Chiller(usize),
    Cupboard(usize),
    Flat(u32),
    Bicycle,
    Road,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    Sort,
    Take(u8),
    Store(u8),
    Visit,
    Give,
    Invite,
    Part,
    Unfold,
    Ride,
    Park,
    Cancel,
}
impl Task {
    pub fn seconds(self) -> f32 {
        match self {
            Self::Sort => 1.12,
            Self::Unfold => 1.35,
            Self::Ride | Self::Park => 0.58,
            Self::Visit | Self::Give | Self::Invite => 0.9,
            _ => 0.65,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Plan {
    pub place: Place,
    pub task: Task,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Job {
    pub plan: Plan,
    pub elapsed: f32,
    pub from: P2,
    pub focus: P2,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Cycle {
    pub at: Option<P2>,
    pub riding: bool,
    pub yaw: f32,
    pub speed: f32,
    pub wheel: f32,
    pub stock: Stock,
}
impl Cycle {
    pub fn mass(&self) -> u32 {
        weight(self.stock)
    }
}
pub fn weight(g: Stock) -> u32 {
    g[0].saturating_add(g[1])
        .saturating_add(g[2].saturating_mul(3))
        .saturating_add(g[3])
}
pub const MAX_LOAD: u32 = 24;
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Step {
    pub at: P2,
    pub room: Option<usize>,
    pub floor: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Companion {
    pub id: u32,
    pub now: Step,
    pub trail: std::collections::VecDeque<Step>,
    pub yaw: f32,
    pub pace: f32,
    pub phase: f32,
    pub day: u32,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Errands {
    pub bike: Cycle,
    pub friend: Option<Companion>,
    pub job: Option<Job>,
    pub completed: u32,
    pub last: Option<Task>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bin {
    pub key: Place,
    pub stock: Stock,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct District {
    pub bins: Vec<Bin>,
    pub players: [Errands; 4],
}
impl Errands {
    pub(crate) fn stand_down(&mut self) {
        self.job = None;
        self.friend = None;
        self.bike.speed = 0.;
        self.bike.riding = false;
    }
}
impl District {
    pub(crate) fn rest(&mut self) {
        for p in &mut self.players {
            p.stand_down()
        }
    }

    pub fn away(&self, id: u32) -> bool {
        self.players
            .iter()
            .any(|p| p.friend.as_ref().is_some_and(|f| f.id == id))
    }
    pub fn shelf(&self, key: Place) -> Option<Stock> {
        self.bins.iter().find(|b| b.key == key).map(|b| b.stock)
    }
}
#[derive(Clone, Debug)]
pub struct Stop {
    pub key: Place,
    pub name: String,
    pub at: P2,
    pub stock: Option<Stock>,
    pub note: String,
    pub options: Vec<(Task, &'static str)>,
}
impl Stop {
    fn new(key: Place, at: P2, name: impl Into<String>, stock: Option<Stock>) -> Self {
        Self {
            key,
            name: name.into(),
            at,
            stock,
            note: String::new(),
            options: Vec::new(),
        }
    }
    pub fn plan(&self, task: Task) -> Plan {
        Plan {
            place: self.key,
            task,
        }
    }
    pub fn permits(&self, task: Task, goods: Stock) -> bool {
        match task {
            Task::Take(i) if i < 4 => {
                self.stock.is_some_and(|s| s[i as usize] > 0) && goods[i as usize] < u32::MAX
            }
            Task::Store(i) if i < 4 => self.stock.is_some_and(|mut s| {
                let j = i as usize;
                if goods[j] == 0 || s[j] == u32::MAX {
                    return false;
                }
                s[j] += 1;
                self.key != Place::Bicycle || weight(s) <= MAX_LOAD
            }),
            _ => self.options.iter().any(|c| c.0 == task),
        }
    }
}
pub fn shelves(r: &Interior, f: u8) -> &[RoomLoot] {
    if f == 0 {
        &r.loots
    } else {
        r.floors.get(f as usize).map_or(&[], |v| v.loots.as_slice())
    }
}
/// The enamel cabinet on the other side of the sales floor. Anchor
/// the action to its handle, outside the solid furniture footprint.
pub fn fridge_handle(r: &Interior) -> Option<P2> {
    use crate::interior::InteriorKind::*;
    if !matches!(r.kind, Food | Drink | Shop | Pharmacy) || r.loots.is_empty() {
        return None;
    }
    let b = r.colliders.get(1)?;
    Some(r.to_world(b.cx - b.cx.signum() * (b.hw + 0.10), b.cy - b.hd * 0.74))
}
fn fridge_present(r: &Interior) -> bool {
    fridge_handle(r).is_some()
}
pub(crate) fn can_reach(r: &Interior, a: P2, b: P2, f: u8) -> bool {
    if a.dist(b) > 2.28 || !r.contains(a) || !r.is_slab_intact(f, b) {
        return false;
    }
    if f == 0 {
        return r.clear_line_inside(a, b, false);
    }
    // Upper floors have a different layout. Check the unbroken walking span
    // up to the edge of the piece, not through its solid centre.
    (1..=6).all(|j| {
        let p = a.lerp(b, 0.125 * j as f32);
        r.is_slab_intact(f, p) && r.step_inside_floor(p, 0.10, f).dist(p) < 0.08
    })
}
impl WorldSim {
    pub fn errands(&self) -> &Errands {
        &self.district.players[self.life_seat()]
    }
    pub fn basket(&self) -> Stock {
        [
            self.inv.food,
            self.inv.water,
            self.inv.coal,
            self.inv.bandage,
        ]
    }
    fn set_basket(&mut self, s: Stock) {
        [
            self.inv.food,
            self.inv.water,
            self.inv.coal,
            self.inv.bandage,
        ] = s;
    }
    pub fn errands_here(&self) -> Vec<Stop> {
        let mut v = vec![];
        if self.sleeping || self.passing || self.dead {
            return v;
        }
        let me = self.errands();
        let a = self.player_at;
        let f = self.player_floor;
        if let Some(i) = self.active_interior {
            let Some(r) = self.interiors.get(i) else {
                return v;
            };
            if !r.contains(a) || !r.is_slab_intact(f, a) {
                return v;
            }
            if self.home_index() == Some(i) {
                if f == 0 {
                    if let Some(p) = r.locker_at.filter(|&p| can_reach(r, a, p, 0)) {
                        let s = &r.stash;
                        let mut stop = Stop::new(
                            Place::Cupboard(i),
                            p,
                            "家里的柜子",
                            Some([s.food, s.water, s.coal, s.bandage]),
                        );
                        stop.note = "与家中储物柜共用".into();
                        v.push(stop);
                    }
                } else if self.assault_over {
                    for n in &self.people.flats {
                        if n.floor != f || !n.at_home() || self.district.away(n.id) {
                            continue;
                        }
                        let Some(at) = self.neighbour_at(n).filter(|&p| can_reach(r, a, p, f))
                        else {
                            continue;
                        };
                        let mut s = Stop::new(Place::Flat(n.id), at, n.name_zh.clone(), None);
                        s.note = format!(
                            "{}人 · 口粮 {:.0} 天 · 取暖 {:.0} 天",
                            n.household.people(),
                            n.food_days.max(0.),
                            n.heat_days.max(0.)
                        );
                        s.options.push((Task::Visit, "聊一聊"));
                        if let Some(need) = self.can_give(n) {
                            s.options.push((
                                Task::Give,
                                if matches!(need, crate::people::Need::Food) {
                                    "送口粮"
                                } else {
                                    "送煤"
                                },
                            ));
                        }
                        if me.friend.is_none() && (n.helped > 0 || n.trust >= 0.5) {
                            s.options.push((Task::Invite, "邀同行"));
                        }
                        v.push(s);
                    }
                }
            }
            if f == 0 {
                let key = Place::Chiller(i);
                let present = fridge_present(r);
                let stock = self.district.shelf(key);
                if let Some(handle) = fridge_handle(r).filter(|&p| can_reach(r, a, p, 0)) {
                    // When a cabinet is dismantled, its contents remain available at its foot.
                    if present || stock.is_some_and(|v| v.iter().any(|&n| n != 0)) {
                        let mut stop = Stop::new(
                            key,
                            handle,
                            if present {
                                "冷藏柜"
                            } else {
                                "冷柜留下的包裹"
                            },
                            r.loots[0].searched.then(|| stock.unwrap_or_default()),
                        );
                        if stop.stock.is_none() {
                            stop.options.push((Task::Sort, "开柜分拣"));
                            stop.note = "前厅与冷柜只分拣一次 · 饮水留在冷柜".into();
                        }
                        v.push(stop);
                    }
                }
            }
            for l in shelves(r, f) {
                if !can_reach(r, a, l.at, f) || self.floor_is_lived_in(i, f, l.at).is_some() {
                    continue;
                }
                let key = Place::Shelf(i, f, l.id);
                let stock = l
                    .searched
                    .then(|| self.district.shelf(key).unwrap_or_default());
                let mut stop = Stop::new(key, l.at, l.label.to_string(), stock);
                if stock.is_none() {
                    stop.options.push((Task::Sort, "开柜分拣"));
                    stop.note = if f == 0
                        && r.loots.first().is_some_and(|first| first.id == l.id)
                        && fridge_present(r)
                    {
                        "饮水和部分口粮存到冷柜 · 其余物品分拣"
                    } else {
                        "取放口粮、饮水、煤、绷带 · 其余随身"
                    }
                    .into();
                } else {
                    stop.note = "这里留下的东西可以回来取".into()
                }
                v.push(stop);
            }
        } else {
            let bike = &me.bike;
            let mut s = Stop::new(Place::Bicycle, a, "载货自行车", None);
            if let Some(p) = bike.at {
                if bike.riding {
                    s.note = format!("载重 {} / {} · 停稳后卸货", bike.mass(), MAX_LOAD);
                    s.options.push((Task::Park, "下车"));
                } else if a.dist(p) <= 2.1 {
                    s.at = p;
                    s.stock = Some(bike.stock);
                    s.note = format!("车筐 {} / {} · 煤占三格", bike.mass(), MAX_LOAD);
                    s.options.push((Task::Ride, "骑车"));
                } else {
                    let d = p.sub(a);
                    s.note = format!(
                        "停车处在{}{}方 {:.0} 米",
                        if d.y.abs() < d.len() * 0.38 {
                            ""
                        } else if d.y > 0. {
                            "北"
                        } else {
                            "南"
                        },
                        if d.x.abs() < d.len() * 0.38 {
                            ""
                        } else if d.x > 0. {
                            "东"
                        } else {
                            "西"
                        },
                        d.len()
                    );
                }
            } else {
                s.options.push((Task::Unfold, "展开车"));
                s.note = "在空旷的街边展开，停在哪里就回哪里取".into();
            }
            v.push(s);
        }
        v.sort_by(|l, r| l.at.dist(a).total_cmp(&r.at.dist(a)));
        if let Some(c) = &me.friend {
            if let Some(n) = self.people.flats.iter().find(|n| n.id == c.id) {
                let mut s = Stop::new(Place::Road, a, format!("与{}同行", n.name_zh), None);
                s.note = "走慢些等一等 · 次日各自回家".into();
                s.options.push((Task::Part, "送回家"));
                v.push(s);
            }
        }
        v
    }
    fn perform_errand(&mut self, s: &Stop, t: Task) -> bool {
        use Task::*;
        let id = self.life_seat();
        match (t, s.key) {
            (Sort, Place::Chiller(i)) => {
                // Resolve both access points through the existing one-shot roll.
                let first = &self.interiors[i].loots[0];
                if first.searched || !fridge_present(&self.interiors[i]) {
                    return false;
                }
                let shelf = Stop::new(Place::Shelf(i, 0, first.id), first.at, "", None);
                return self.perform_errand(&shelf, Sort);
            }
            (Sort, Place::Shelf(i, f, key)) => {
                let Some(li) = shelves(&self.interiors[i], f)
                    .iter()
                    .position(|l| l.id == key && !l.searched)
                else {
                    return false;
                };
                let before = self.basket();
                self.collect_room(i, f, li);
                let mut stock = self.basket();
                for j in 0..4 {
                    stock[j] = stock[j].saturating_sub(before[j])
                }
                self.set_basket(before);
                if f == 0 && li == 0 && fridge_present(&self.interiors[i]) {
                    // A single allocation regardless of which person opened which door.
                    let cold = [stock[0] / 2, stock[1], 0, 0];
                    stock[0] -= cold[0];
                    stock[1] = 0;
                    self.district.bins.push(Bin {
                        key: Place::Chiller(i),
                        stock: cold,
                    });
                }
                self.district.bins.push(Bin { key: s.key, stock });
            }
            (Take(index) | Store(index), _) => {
                let Some(mut stock) = s.stock else {
                    return false;
                };
                let mut bag = self.basket();
                if !s.permits(t, bag) {
                    return false;
                }
                let j = index as usize;
                if matches!(t, Take(_)) {
                    stock[j] -= 1;
                    bag[j] += 1
                } else {
                    stock[j] += 1;
                    bag[j] -= 1
                }
                match s.key {
                    Place::Bicycle => self.district.players[id].bike.stock = stock,
                    Place::Cupboard(i) => {
                        let c = &mut self.interiors[i].stash;
                        [c.food, c.water, c.coal, c.bandage] = stock;
                    }
                    Place::Shelf(..) | Place::Chiller(_) => {
                        if let Some(b) = self.district.bins.iter_mut().find(|b| b.key == s.key) {
                            b.stock = stock
                        } else {
                            self.district.bins.push(Bin { key: s.key, stock })
                        }
                    }
                    _ => return false,
                }
                self.set_basket(bag);
            }
            (Give | Visit | Invite, Place::Flat(fid)) => {
                let Some(fi) = self.people.flats.iter().position(|n| n.id == fid) else {
                    return false;
                };
                if t == Give {
                    return self.help_neighbour(fi);
                }
                if t == Visit {
                    self.visit_only(fi);
                    return true;
                }
                let friend = Companion {
                    id: fid,
                    now: Step {
                        at: s.at,
                        room: self.active_interior,
                        floor: self.player_floor,
                    },
                    trail: Default::default(),
                    yaw: self.player_facing,
                    phase: 0.,
                    pace: 0.,
                    day: clock::day_index(self.hour),
                };
                self.district.players[id].friend = Some(friend);
            }
            (Part, Place::Road) => self.district.players[id].friend = None,
            (Unfold | Ride | Park, Place::Bicycle) => {
                let b = &mut self.district.players[id].bike;
                b.riding = t == Ride;
                b.at = Some(self.player_at);
                b.yaw = self.player_facing;
                b.speed = 0.;
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn life_step(&mut self, input: &SimInput, dt: f32, ground: &Ground) -> bool {
        let id = self.life_seat();
        self.guide(ground, dt);
        let mut job = self.district.players[id].job.take();
        if input.toggle_sleep
            || input.wish_move.len() > 0.05
            || self.dead
            || self.sleeping
            || self.passing
            || input.floor_delta != 0
            || input.interact_just_pressed
            || input.interact_held
            || matches!(
                input.errand,
                Some(Plan {
                    task: Task::Cancel,
                    ..
                })
            )
        {
            if job.is_some() {
                self.say("已收手，东西还在原处。", "Stopped. Nothing moved.")
            }
            return job.is_some();
        }
        if job.is_none() {
            let Some(plan) = input.errand else {
                return false;
            };
            let Some(s) = self
                .errands_here()
                .into_iter()
                .find(|s| s.key == plan.place && s.permits(plan.task, self.basket()))
            else {
                return false;
            };
            if matches!(plan.task, Task::Unfold | Task::Ride)
                && (!ground.free(self.player_at, 0.56) || ground.on_ice(self.player_at))
            {
                self.say("去街边空地再试。", "Find an open spot on the pavement.");
                return true;
            }
            job = Some(Job {
                plan,
                elapsed: 0.,
                from: self.player_at,
                focus: s.at,
            });
        }
        let mut j = job.unwrap();
        if j.plan.task != Task::Park && j.from.dist(self.player_at) > 0.2 {
            return false;
        }
        let d = if j.plan.task == Task::Park {
            P2::default()
        } else {
            j.focus.sub(self.player_at)
        };
        if d.len() > 0.04 {
            self.player_facing = d.y.atan2(d.x)
        }
        j.elapsed += dt;
        if j.elapsed < j.plan.task.seconds() {
            self.district.players[id].job = Some(j);
            self.prompt = "正在动手 · 移动可中断".into();
            return true;
        }
        let success = self
            .errands_here()
            .into_iter()
            .find(|s| s.key == j.plan.place && s.permits(j.plan.task, self.basket()))
            .is_some_and(|s| self.perform_errand(&s, j.plan.task));
        if success {
            let me = &mut self.district.players[id];
            me.last = Some(j.plan.task);
            me.completed = me.completed.wrapping_add(1);
            match j.plan.task {
                Task::Visit => {}
                Task::Give => self.say("东西交到邻居手里了。", "Your neighbour took the supplies."),
                Task::Invite => self.say("一块走吧，别走太快。", "Let's go together."),
                Task::Part => self.say("说好各自回家。", "Your neighbour is heading home."),
                Task::Sort => self.say(
                    "分拣好了，从柜子里挑需要的拿。",
                    "Sorted. Take what you need.",
                ),
                Task::Ride => self.say(
                    "骑车中 · 在街坊里下车。",
                    "Riding. Use the neighbourhood panel to park.",
                ),
                Task::Unfold => self.say("车展开了。可以装货、骑车。", "Bicycle ready."),
                Task::Park => self.say("车停在这里。", "Parked here."),
                _ => {}
            }
        } else {
            self.say("情况变了，请再看看。", "Check again. Things changed.")
        }
        true
    }

    // Follow actual traversed ground, including the player's stair and door
    // transitions. Never steer across a diagonal by cutting through a building.
    fn guide(&mut self, ground: &Ground, dt: f32) {
        let id = self.life_seat();
        let target = Step {
            at: self.player_at,
            room: self.active_interior,
            floor: self.player_floor,
        };
        let Some(c) = self.district.players[id].friend.as_mut() else {
            return;
        };
        let Some(n) = self
            .people
            .flats
            .iter()
            .find(|n| n.id == c.id && n.at_home())
        else {
            self.district.players[id].friend = None;
            return;
        };
        if c.day != clock::day_index(self.hour) || self.dead || self.passing || self.sleeping {
            self.district.players[id].friend = None;
            return;
        }
        let last = c.trail.back().copied().unwrap_or(c.now);
        if last.at.dist(target.at) > 6.0 || c.trail.len() > 104 {
            self.district.players[id].friend = None;
            self.say("走散了，邻居先回家了。", "Your neighbour went home.");
            return;
        }
        if last.at.dist(target.at) > 0.29 || last.room != target.room || last.floor != target.floor
        {
            c.trail.push_back(target)
        }
        c.pace = 0.;
        let mut budget = dt
            * if n.household.old() {
                1.84
            } else if c.trail.len() > 10 {
                4.3
            } else {
                2.9
            };
        while let Some(next) = c.trail.front().copied() {
            if budget <= 0.001 {
                break;
            }
            if next.floor != c.now.floor || next.room != c.now.room {
                // Only cross at the recorded threshold.
                c.now = next;
                c.trail.pop_front();
                continue;
            }
            if c.trail.len() <= 4
                && c.now.floor == target.floor
                && c.now.room == target.room
                && c.now.at.dist(target.at) < 1.18
            {
                break;
            }
            let gap = next.at.sub(c.now.at);
            if gap.len() < 0.065 {
                c.trail.pop_front();
                continue;
            }
            let p = c.now.at.add(gap.norm().mul(budget.min(gap.len())));
            let walk = ground.step_with_interiors_on_floor(
                &self.interiors,
                c.now.at,
                p,
                0.29,
                c.now.floor,
                false,
            );
            let delta = walk.dist(c.now.at);
            if delta < 0.001 || delta > budget + 0.08 || walk.dist(next.at) >= gap.len() {
                break;
            }
            c.now.at = walk;
            c.yaw = gap.y.atan2(gap.x);
            c.pace += delta / dt.max(0.001);
            c.phase = (c.phase + delta * 3.75) % std::f32::consts::TAU;
            budget -= delta;
        }
    }
    pub(crate) fn cycle_move(&mut self, input: &SimInput, ground: &Ground, dt: f32) -> bool {
        let id = self.life_seat();
        let b = &mut self.district.players[id].bike;
        if !b.riding {
            return false;
        }
        if self.dead
            || self.active_interior.is_some()
            || self.sleeping
            || self.passing
            || b.at.is_none_or(|p| p.dist(self.player_at) > 0.5)
        {
            b.riding = false;
            b.speed = 0.;
            return false;
        }
        let wish = input.wish_move;
        let load = b.mass() as f32 / MAX_LOAD as f32;
        let mut goal = 0.;
        if wish.len() > 0.05 {
            let d = wish.y.atan2(wish.x) - b.yaw;
            let turn = d.sin().atan2(d.cos());
            let max_turn = dt * (4.4 - 0.22 * b.speed);
            b.yaw += turn.clamp(-max_turn, max_turn);
            goal = (if input.sprinting { 8.25 } else { 5.6 })
                * (1. - 0.26 * load)
                * turn.cos().max(0.);
        }
        b.speed += (goal - b.speed).clamp(-18. * dt, dt * (5.8 - 2.9 * load));
        let heading = P2::new(b.yaw.cos(), b.yaw.sin());
        let start = self.player_at;
        let mut remaining = dt * b.speed;
        while remaining > 0.0001 {
            let step = remaining.min(0.18);
            let next = self.player_at.add(heading.mul(step));
            if ground.on_ice(next)
                || !ground.in_playable_land(next)
                || !ground.free(next, 0.61)
                || !ground.free(next.add(heading.mul(0.65)), 0.27)
                || !ground.free(next.sub(heading.mul(0.65)), 0.27)
            {
                b.speed = 0.;
                break;
            }
            self.player_at = next;
            remaining -= step;
        }
        b.at = Some(self.player_at);
        let d = self.player_at.dist(start);
        b.wheel = (b.wheel + d / 0.34).rem_euclid(std::f32::consts::TAU);
        self.player_phase = b.wheel;
        self.player_speed = d / dt.max(0.001);
        self.player_facing = b.yaw;
        self.player_gait = if d > 0.001 {
            crate::forces::Gait::Walk
        } else {
            crate::forces::Gait::Still
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::{from_bytes, to_bytes};
    fn town() -> (WorldSim, Ground) {
        let (city, _) = crate::load_heihe().unwrap();
        let s = WorldSim::with_seed(&city, 41);
        let g = Ground::new_with_interiors(&city, &s.interiors);
        (s, g)
    }
    fn action(s: &mut WorldSim, g: &Ground, p: Plan) -> bool {
        let n = s.errands().completed;
        s.life_step(
            &SimInput {
                errand: Some(p),
                ..Default::default()
            },
            0.1,
            g,
        );
        for _ in 0..16 {
            s.life_step(&Default::default(), 0.1, g);
        }
        s.errands().completed != n
    }
    fn shelf(s: &mut WorldSim) -> Plan {
        let (i, l) = s
            .interiors
            .iter()
            .enumerate()
            .find_map(|(i, r)| {
                r.loots
                    .iter()
                    .find(|l| r.contains(l.at) && r.clear_line_inside(l.at, l.at, false))
                    .map(|l| (i, l.clone()))
            })
            .unwrap();
        s.active_interior = Some(i);
        s.player_at = l.at;
        Plan {
            place: Place::Shelf(i, 0, l.id),
            task: Task::Sort,
        }
    }
    #[test]
    fn interrupted_sort_and_fast_pickup_share_one_inventory() {
        let (mut s, g) = town();
        let op = shelf(&mut s);
        let before = s.basket();
        let mut fast = s.clone();
        if let Place::Shelf(i, f, key) = op.place {
            let li = shelves(&fast.interiors[i], f)
                .iter()
                .position(|l| l.id == key)
                .unwrap();
            fast.collect_room(i, f, li);
        }
        assert!(!action(&mut fast, &g, op));
        s.life_step(
            &SimInput {
                errand: Some(op),
                ..Default::default()
            },
            0.12,
            &g,
        );
        assert!(s.errands().job.is_some());
        s.life_step(
            &SimInput {
                wish_move: P2::new(1., 0.),
                ..Default::default()
            },
            0.05,
            &g,
        );
        assert_eq!(s.basket(), before);
        assert!(s.errands().job.is_none());
        assert!(s.district.bins.is_empty());
        assert!(action(&mut s, &g, op));
        assert!(!action(&mut s, &g, op));
        let mut back = from_bytes(&to_bytes(&s).unwrap()).unwrap();
        for (i, n) in back.district.shelf(op.place).unwrap().iter().enumerate() {
            for _ in 0..*n {
                assert!(action(
                    &mut back,
                    &g,
                    Plan {
                        task: Task::Take(i as u8),
                        ..op
                    }
                ))
            }
            assert!(!action(
                &mut back,
                &g,
                Plan {
                    task: Task::Take(i as u8),
                    ..op
                }
            ));
        }
        assert_eq!(fast.basket(), back.basket());
        assert_eq!(s.basket(), before);
        back.inv.food += 1;
        assert!(action(
            &mut back,
            &g,
            Plan {
                task: Task::Store(0),
                ..op
            }
        ));
        assert_eq!(back.district.shelf(op.place), Some([1, 0, 0, 0]));
        back.active_interior = None;
        assert!(!action(
            &mut back,
            &g,
            Plan {
                task: Task::Take(0),
                ..op
            }
        ));
    }
    #[test]
    fn the_fridge_and_counter_share_one_roll_and_keep_separate_stock() {
        let (mut s, g) = town();
        let i = 358;
        let r = &s.interiors[i];
        let handle = fridge_handle(r).unwrap();
        let front = Place::Shelf(i, 0, r.loots[0].id);
        let cooler = Place::Chiller(i);
        s.active_interior = Some(i);
        s.player_at = r.step_inside(handle.sub(r.u.mul(0.47)), 0.35);
        let mut quick = s.clone();
        let before = s.basket();
        quick.collect_room(i, 0, 0);
        let plan = Plan {
            place: cooler,
            task: Task::Sort,
        };
        assert!(action(&mut s, &g, plan));
        assert!(!action(&mut s, &g, plan));
        let warm = s.district.shelf(front).unwrap();
        let cold = s.district.shelf(cooler).unwrap();
        assert_eq!(warm[1], 0);
        assert!(cold[1] > 0);
        for j in 0..4 {
            assert_eq!(before[j] + warm[j] + cold[j], quick.basket()[j]);
        }
        assert!(action(
            &mut s,
            &g,
            Plan {
                place: cooler,
                task: Task::Take(1)
            }
        ));
        let mut s = from_bytes(&to_bytes(&s).unwrap()).unwrap();
        assert_eq!(s.district.shelf(cooler).unwrap()[1], cold[1] - 1);
        assert_eq!(s.district.shelf(front), Some(warm));
        s.player_at = s.interiors[i].loots[0].at;
        assert!(!action(
            &mut s,
            &g,
            Plan {
                place: front,
                task: Task::Sort
            }
        ));
        assert!(!action(
            &mut s,
            &g,
            Plan {
                place: cooler,
                task: Task::Store(1)
            }
        ));
    }
    #[test]
    fn a_loaded_bicycle_stays_where_it_was_parked() {
        let (mut s, g) = town();
        let plan = |task| Plan {
            place: Place::Bicycle,
            task,
        };
        assert!(action(&mut s, &g, plan(Task::Unfold)));
        s.inv.coal = 12;
        for _ in 0..8 {
            assert!(action(&mut s, &g, plan(Task::Store(2))))
        }
        assert_eq!(s.inv.coal, 4);
        assert!(!action(&mut s, &g, plan(Task::Store(2))));
        assert!(!action(&mut s, &g, plan(Task::Take(222))));
        assert!(action(&mut s, &g, plan(Task::Ride)));
        let from = s.player_at;
        for _ in 0..8 {
            assert!(s.cycle_move(
                &SimInput {
                    wish_move: P2::new(1., 0.),
                    ..Default::default()
                },
                &g,
                0.1
            ))
        }
        assert!(s.player_at.dist(from) > 0.05);
        assert!(action(&mut s, &g, plan(Task::Park)));
        let at = s.player_at;
        s.player_at = s.player_at.add(P2::new(8., 4.));
        let mut back = from_bytes(&to_bytes(&s).unwrap()).unwrap();
        assert_eq!(back.errands().bike.at, Some(at));
        assert!(!action(&mut back, &g, plan(Task::Unfold)));
        assert!(!action(&mut back, &g, plan(Task::Take(2))));
        back.player_at = at;
        assert!(action(&mut back, &g, plan(Task::Take(2))));
        assert_eq!(back.inv.coal, 5);
        assert_eq!(back.errands().bike.stock[2], 7);
    }
    #[test]
    fn a_chat_is_free_a_gift_counts_once_and_the_walk_ends_the_next_day() {
        let (mut s, g) = town();
        s.assault_over = true;
        s.dawn_survived = true;
        s.hour = 36.;
        s.deal_people();
        let i = s.people.flats.iter().position(|n| n.at_home()).unwrap();
        let n = &mut s.people.flats[i];
        n.asking = Some(crate::people::Need::Food);
        n.food_days = 0.;
        n.heat_days = 4.;
        let fid = n.id;
        let op = |task| Plan {
            place: Place::Flat(fid),
            task,
        };
        s.active_interior = s.home_index();
        s.player_floor = s.people.flats[i].floor;
        s.player_at = s.neighbour_at(&s.people.flats[i]).unwrap();
        s.inv.food = 2;
        assert!(action(&mut s, &g, op(Task::Visit)));
        assert_eq!(s.inv.food, 2);
        assert!(action(&mut s, &g, op(Task::Give)));
        assert_eq!(s.inv.food, 1);
        assert_eq!(s.people.flats[i].helped, 1);
        assert!(action(&mut s, &g, op(Task::Invite)));
        assert!(s.district.away(fid));
        let mut back = from_bytes(&to_bytes(&s).unwrap()).unwrap();
        assert!(!action(&mut back, &g, op(Task::Give)));
        assert_eq!(back.inv.food, 1);
        assert!(back.district.away(fid));
        back.hour += 24.;
        back.life_step(&Default::default(), 0.1, &g);
        assert!(!back.district.away(fid));
        assert_eq!(back.people.flats[i].helped, 1);
    }
}
