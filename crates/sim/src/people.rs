//! L4's second part: the neighbours (docs/DESIGN.md, "People"). The flats
//! above yours in the stairwell, each with who lives there, what they have
//! left, how far they trust you, and whether they would warn you, share with
//! you, or report you. Old people alone run out of food and heat first. Men
//! are taken in the searches. Some flats were empty before the war, and more
//! empty as people are taken or die. Some neighbours report what they see of
//! you: out after curfew, shots from your flat, a flat left empty, helping
//! others, not registering. The numbers live in data/people.json, each with
//! its source and basis; the research is docs/research/people.md.
//!
//! Rolls here come from the run's seed through `hash01`, not from the world's
//! random stream, so adding the neighbours changes nothing else in a run.

use crate::clock;
use crate::geom::{hash01, P2};
use crate::survival::{SimInput, TickOutput, WorldSim, DAWN_HOUR};
use serde_json::Value;
use std::sync::OnceLock;

/// Who lives in a flat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Household {
    /// Nobody: gone south for the winter, moved away, or the flat never sold.
    #[default]
    Empty,
    /// One old person.
    OldAlone,
    /// An old couple.
    OldCouple,
    /// Parents of working age and a child.
    Family,
    /// A couple of working age.
    Couple,
    /// A man of working age on his own.
    Single,
}

impl Household {
    pub fn key(self) -> &'static str {
        match self {
            Household::Empty => "empty",
            Household::OldAlone => "old_alone",
            Household::OldCouple => "old_couple",
            Household::Family => "family",
            Household::Couple => "couple",
            Household::Single => "single",
        }
    }
    pub const ALL: [Household; 6] = [Household::Empty, Household::OldAlone, Household::OldCouple, Household::Family, Household::Couple, Household::Single];
    pub fn old(self) -> bool {
        matches!(self, Household::OldAlone | Household::OldCouple)
    }
    pub fn people(self) -> u8 {
        match self {
            Household::Empty => 0,
            Household::OldAlone | Household::Single => 1,
            Household::OldCouple | Household::Couple => 2,
            Household::Family => 3,
        }
    }
    /// A man of fighting age lives here.
    pub fn has_man(self) -> bool {
        matches!(self, Household::Family | Household::Couple | Household::Single)
    }
}

/// What a neighbour would do with what they know of you. Nobody is told:
/// you learn it from what they do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stance {
    /// Keeps to themselves; warms to you if you help.
    #[default]
    Quiet,
    /// Shares, checks on others, warns.
    Helper,
    /// Reports to the commandant's office.
    Informer,
}

/// Where a neighbour is now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Fate {
    #[default]
    Home,
    /// The flat was empty before the war.
    Away,
    /// Taken by the soldiers; back at `back_at` if ever.
    Taken,
    Dead,
}

/// What a neighbour has come to ask you for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Need {
    Food,
    Coal,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Neighbour {
    pub id: u32,
    /// Floor of the home building (1 is the floor above yours) and which side
    /// of the stairwell (-1 or 1).
    pub floor: u8,
    pub side: i8,
    pub household: Household,
    pub name_zh: String,
    pub name_en: String,
    /// The one you deal with is a woman.
    pub woman: bool,
    pub stance: Stance,
    /// Keeps the stairwell's list of residents for the residents' committee.
    pub unit_head: bool,
    /// How far they trust you, 0 to 1.
    pub trust: f32,
    pub fate: Fate,
    pub back_at: Option<f32>,
    /// When they died, and whether anyone has found them.
    pub died_at: Option<f32>,
    pub found: bool,
    /// Days of food and of heat left in the flat.
    pub food_days: f32,
    pub heat_days: f32,
    /// Days in a row without heat, and without food.
    pub cold_days: f32,
    pub hungry_days: f32,
    /// They have come down to ask you for something and wait for it.
    pub asking: Option<Need>,
    /// The day you last talked with them.
    pub talked_day: Option<u32>,
    /// Times you helped them, and times they helped you.
    pub helped: u32,
    pub gave: u32,
    /// The man of the household was taken (the rest stay).
    pub man_taken: bool,
    /// Released after signing: reports from now on.
    pub turned: bool,
    /// The informers have weighed reporting the man of this flat (once).
    pub weighed: bool,
}

impl Neighbour {
    pub fn at_home(&self) -> bool {
        self.fate == Fate::Home
    }
    /// The household has a man of fighting age: a family, a couple, or a
    /// man living alone.
    pub fn has_man(&self) -> bool {
        self.household.has_man() && (self.household != Household::Single || !self.woman)
    }
    /// A man of fighting age is in the flat now.
    pub fn man_here(&self) -> bool {
        self.at_home() && self.has_man() && !self.man_taken
    }
    pub fn reports(&self) -> bool {
        self.at_home() && (self.stance == Stance::Informer || self.turned)
    }
}

/// The neighbours of the home building, and what they know of you.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct People {
    pub dealt: bool,
    pub flats: Vec<Neighbour>,
    /// What they have seen of you since the last report: nights out in the
    /// curfew, shots from the building, help you have given.
    pub seen_curfew: u32,
    pub heard_shots: u32,
    pub known_helping: f32,
    /// The registration deadline has passed without your slip: noticed once,
    /// and waiting to be told.
    pub unregistered_noted: bool,
    pub seen_unregistered: bool,
    /// Your flat has been empty since this hour (you are away).
    pub empty_since: Option<f32>,
    pub empty_reported: bool,
    /// The unit head has handed the stairwell's list to the commandant's office.
    pub list_given: bool,
    /// The last wave and visit a neighbour warned you of (their hour).
    pub warned_wave: Option<f32>,
    pub warned_visit: Option<f32>,
    /// The last day an informer was asked about you, and the day you were last
    /// out in the curfew (counted once a night).
    pub curfew_day: Option<u32>,
    pub shots_day: Option<u32>,
    /// For the record, the bots and the days that pass at a glance.
    pub knocks: u32,
    pub warnings: u32,
    pub reports: u32,
    pub reported_suspicion: f32,
    pub deaths: u32,
    pub taken: u32,
    pub given: u32,
    pub received: u32,
    pub news: u32,
}

impl People {
    pub fn living(&self) -> usize {
        self.flats.iter().filter(|n| n.at_home()).count()
    }
}

pub struct Table {
    root: Value,
}

static TABLE: OnceLock<Table> = OnceLock::new();

/// The table, read once from data/people.json.
pub fn get() -> &'static Table {
    TABLE.get_or_init(|| {
        let path = crate::data_dir().join("people.json");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        Table::from_json(&text).unwrap_or_else(|e| panic!("{e}"))
    })
}

impl Table {
    pub fn from_json(source: &str) -> Result<Table, String> {
        let root: Value = serde_json::from_str(source).map_err(|e| format!("people.json: {e}"))?;
        for part in ["building", "households", "names", "stocks", "cold", "stance", "trust", "warn", "asks", "reports", "taken", "list"] {
            if root.get(part).is_none() {
                return Err(format!("people.json has no {part}"));
            }
        }
        for h in Household::ALL {
            if root.pointer(&format!("/households/{}", h.key())).and_then(Value::as_f64).is_none() {
                return Err(format!("people.json: no share for households/{}", h.key()));
            }
        }
        Ok(Table { root })
    }

    pub fn num(&self, part: &str, key: &str) -> f32 {
        self.root
            .pointer(&format!("/{part}/{key}"))
            .and_then(Value::as_f64)
            .unwrap_or_else(|| panic!("people.json has no {part}/{key}")) as f32
    }

    /// A number drawn evenly between `<key>_from` and `<key>_to`.
    pub fn between(&self, part: &str, key: &str, roll: f32) -> f32 {
        let lo = self.num(part, &format!("{key}_from"));
        let hi = self.num(part, &format!("{key}_to"));
        lo + (hi - lo) * roll.clamp(0.0, 1.0)
    }

    fn texts(&self, part: &str, key: &str) -> Vec<&str> {
        self.root
            .pointer(&format!("/{part}/{key}"))
            .and_then(Value::as_array)
            .unwrap_or_else(|| panic!("people.json has no list {part}/{key}"))
            .iter()
            .filter_map(Value::as_str)
            .collect()
    }

    /// Which household a roll in [0, 1) falls on, by the shares.
    pub fn household(&self, roll: f32) -> Household {
        let total: f32 = Household::ALL.iter().map(|h| self.num("households", h.key())).sum();
        let mut x = roll * total;
        for h in Household::ALL {
            x -= self.num("households", h.key());
            if x < 0.0 {
                return h;
            }
        }
        Household::Couple
    }
}

/// Ids of neighbours as figures, clear of the market's sellers and the rooms' own.
pub const NPC_BASE: u32 = 920_000;

impl WorldSim {
    fn people_roll(&self, who: u32, what: u32, day: u32) -> f32 {
        hash01(self.seed as i64 ^ ((who as i64) << 24) ^ ((day as i64) << 4), 0x9E00 ^ what)
    }

    /// Who lives above you: dealt once, from the run's seed, for the floors of
    /// the home building.
    pub fn deal_people(&mut self) {
        if self.people.dealt {
            return;
        }
        let Some(home) = self.home_index() else { return };
        let t = get();
        let floors = self.interiors[home].num_floors.max(2);
        let per_floor = t.num("building", "flats_per_floor").max(1.0) as i8;
        let surnames = t.texts("names", "surnames");
        let pinyin = t.texts("names", "pinyin");
        let mut used = Vec::new();
        let mut flats = Vec::new();
        let mut id = 0u32;
        for floor in 1..floors {
            for k in 0..per_floor {
                let side = if k % 2 == 0 { -1 } else { 1 };
                let household = t.household(self.people_roll(id, 1, 0));
                let woman = self.people_roll(id, 2, 0) < t.num("names", "woman_share");
                // A surname not yet used in the stairwell.
                let mut si = (self.people_roll(id, 3, 0) * surnames.len() as f32) as usize % surnames.len();
                while used.contains(&si) && used.len() < surnames.len() {
                    si = (si + 1) % surnames.len();
                }
                used.push(si);
                let (zh, en) = name(household, woman, surnames[si], pinyin.get(si).copied().unwrap_or("?"));
                let r = self.people_roll(id, 4, 0);
                let stance = if r < t.num("stance", "informer") {
                    Stance::Informer
                } else if r < t.num("stance", "informer") + t.num("stance", "helper") {
                    Stance::Helper
                } else {
                    Stance::Quiet
                };
                let trust = match stance {
                    Stance::Helper => t.num("trust", "helper"),
                    Stance::Quiet => t.num("trust", "quiet"),
                    Stance::Informer => t.num("trust", "informer"),
                };
                let old = household.old();
                let food_days = t.between("stocks", if old { "old_food_days" } else { "food_days" }, self.people_roll(id, 5, 0));
                let heat_days = t.between("stocks", if old { "old_heat_days" } else { "heat_days" }, self.people_roll(id, 6, 0));
                flats.push(Neighbour {
                    id,
                    floor,
                    side,
                    household,
                    name_zh: zh,
                    name_en: en,
                    woman,
                    stance,
                    trust,
                    fate: if household == Household::Empty { Fate::Away } else { Fate::Home },
                    food_days,
                    heat_days,
                    ..Default::default()
                });
                id += 1;
            }
        }
        // The unit head keeps the stairwell's file on every flat: an old
        // household if there is one (retired people take it on), else the
        // lowest flat lived in.
        if let Some(h) = flats.iter_mut().filter(|n| n.fate == Fate::Home).min_by_key(|n| (!n.household.old(), n.id)) {
            h.unit_head = true;
            h.name_zh = format!("单元长{}", h.name_zh);
            h.name_en = format!("{} (unit head)", h.name_en);
        }
        self.people.flats = flats;
        self.people.dealt = true;
    }

    /// Where a neighbour stands in their flat (world position, on their floor).
    pub fn neighbour_at(&self, n: &Neighbour) -> Option<P2> {
        let home = self.home_index()?;
        let intr = &self.interiors[home];
        Some(intr.to_world(n.side as f32 * intr.half_w * 0.5, intr.depth * 0.45))
    }

    /// The neighbours a figure should be drawn for: at home, from the first
    /// morning of the occupation (before it, the building is the night's).
    pub fn neighbours_shown(&self) -> Vec<(u32, u8, P2)> {
        if !self.assault_over {
            return Vec::new();
        }
        self.people
            .flats
            .iter()
            .filter(|n| n.at_home() && !self.district.away(n.id))
            .filter_map(|n| self.neighbour_at(n).map(|p| (NPC_BASE + n.id, n.floor, p)))
            .collect()
    }

    fn at_home_now(&self) -> bool {
        self.active_interior.is_some() && self.active_interior == self.home_index()
    }

    /// A neighbour knocks: the message, and a count the passing days stop on.
    fn knock(&mut self, zh: &str, en: &str) {
        self.people.knocks += 1;
        self.say(zh, en);
    }

    /// Each morning: the flats use up a day of food and heat; old people alone
    /// in the cold weaken and die; men are taken; informers report.
    /// `morning` is which morning this is: days skipped while you were held
    /// are each lived through here, one at a time.
    pub(crate) fn people_morning(&mut self, morning: u32) {
        if !self.assault_over || morning < 2 {
            return;
        }
        self.deal_people();
        let t = get();
        let o = crate::occupation::get();
        let now = DAWN_HOUR + (morning - 1) as f32 * 24.0;
        let day = clock::day_index(now);
        let t_out = crate::living::get().outdoor_c(self.seed, now);
        let cold_c = t.num("cold", "below_c");
        let n_flats = self.people.flats.len();
        for i in 0..n_flats {
            let n = self.people.flats[i].clone();
            match n.fate {
                Fate::Taken => {
                    if n.back_at.is_some_and(|b| now >= b) {
                        let turned = self.people_roll(n.id, 20, day) < o.num("detention", "cooperate_p");
                        let f = &mut self.people.flats[i];
                        f.fate = Fate::Home;
                        f.back_at = None;
                        f.turned |= turned;
                        f.food_days = f.food_days.max(1.0);
                        f.trust *= t.num("trust", "after_detention_mul");
                        let (zh, en) = (f.name_zh.clone(), f.name_en.clone());
                        self.people.news += 1;
                        self.say(&format!("{zh}回来了，瘦了一圈，什么都不肯说。"), &format!("{en} is back, thinner, and will not talk about it."));
                    }
                    continue;
                }
                Fate::Dead => {
                    // Found by the smell, or by someone going up.
                    if !n.found && n.died_at.is_some_and(|d| now - d >= t.num("cold", "found_after_days") * 24.0) {
                        self.people.flats[i].found = true;
                        self.people.news += 1;
                        let (zh, en) = (n.name_zh.clone(), n.name_en.clone());
                        self.say(&format!("楼里的人在{zh}家里发现了人，已经走了好几天了。"), &format!("Someone in the stairwell found {en} dead in the flat. It had been days."));
                    }
                    continue;
                }
                Fate::Away => continue,
                Fate::Home => {}
            }
            let old = n.household.old();
            // A day of food and of heat. Families and couples go out for more;
            // the old wait for aid or for you.
            // A day with less than a day's food or heat left is a day without.
            let had_food = n.food_days >= 1.0;
            let had_heat = n.heat_days >= 1.0;
            let mut food = (n.food_days - 1.0).max(0.0);
            let mut heat = (n.heat_days - 1.0).max(0.0);
            let restock = if old { t.num("stocks", "old_restock_p_day") } else { t.num("stocks", "restock_p_day") };
            if self.people_roll(n.id, 7, day) < restock {
                food += t.num("stocks", "restock_food_days");
                heat += t.num("stocks", "restock_heat_days");
            }
            let flat_c = t_out + crate::living::get().num("building", "above_outdoor_c");
            let cold = !had_heat && flat_c < cold_c;
            let death_roll = self.people_roll(n.id, 8, day);
            let f = &mut self.people.flats[i];
            f.food_days = food.max(0.0);
            f.heat_days = heat.max(0.0);
            f.cold_days = if cold { f.cold_days + 1.0 } else { (f.cold_days - 1.0).max(0.0) };
            f.hungry_days = if had_food { 0.0 } else { f.hungry_days + 1.0 };
            // The old die of the cold first, and of hunger; and, in a broken
            // city, of what would not have killed them before, less often if
            // someone looks in on them.
            if old {
                let over = (f.cold_days - t.num("cold", "old_days_before_risk")).max(0.0);
                let checked = f.talked_day.is_some_and(|d| day.saturating_sub(d) as f32 <= t.num("cold", "checked_within_days"));
                let base = t.num("cold", "old_base_p_day") * if checked { t.num("cold", "checked_mul") } else { 1.0 };
                let p = base + (over * t.num("cold", "old_death_p_per_day")).min(t.num("cold", "old_death_p_max"));
                let starving = f.hungry_days >= t.num("cold", "hunger_death_days");
                if starving || death_roll < p {
                    f.fate = Fate::Dead;
                    f.died_at = Some(now);
                    f.asking = None;
                    self.people.deaths += 1;
                    continue;
                }
            }
            // In need, they come down and ask for what would kill them first:
            // the old in a cold flat for coal (the cold takes a week or two,
            // hunger forty days), then anyone for food.
            let need = if old && f.heat_days < t.num("asks", "heat_below_days") && flat_c < cold_c {
                Some(Need::Coal)
            } else if f.food_days < t.num("asks", "food_below_days") {
                Some(Need::Food)
            } else {
                None
            };
            f.asking = need.filter(|_| f.trust >= t.num("asks", "trust_at") || old);
            // Taken from home, the men more than the women.
            let p_taken = if f.has_man() && !f.man_taken { t.num("taken", "man_p_day") } else { t.num("taken", "other_p_day") };
            if self.people_roll(n.id, 9, day) < p_taken {
                self.neighbour_taken(i, now, "夜里有人被带走了");
            }
        }
        self.unit_head_list(morning, day);
        self.informers_report(now, day);
        self.neighbours_give(day);
    }

    /// Taken by the soldiers: the man of the house if there is one, else the
    /// household. Back after days to months, as you would be.
    pub(crate) fn neighbour_taken(&mut self, i: usize, now: f32, how_zh: &str) {
        let o = crate::occupation::get();
        let day = clock::day_index(now);
        let n = self.people.flats[i].clone();
        if !n.at_home() {
            return;
        }
        self.people.taken += 1;
        self.people.news += 1;
        let days = o.detention_days(self.people_roll(n.id, 10, day), self.people_roll(n.id, 11, day));
        if n.has_man() && !n.man_taken && n.household != Household::Single {
            // The man goes; the rest of the flat stays, with less coming in.
            let f = &mut self.people.flats[i];
            f.man_taken = true;
            self.say(&format!("{how_zh}：{}那边，男人被带走了。", n.name_zh), &format!("A man was taken from {}.", n.name_en));
            return;
        }
        let f = &mut self.people.flats[i];
        f.fate = Fate::Taken;
        f.asking = None;
        f.back_at = days.map(|d| now + d * 24.0);
        self.say(&format!("{how_zh}：{}被带走了。", n.name_zh), &format!("{} was taken.", n.name_en));
    }

    /// A search of the home building (the sweep, a wave): each flat is gone
    /// through, and some men are taken, at the same odds as you.
    pub(crate) fn people_searched(&mut self, wave: bool) {
        if !self.people.dealt {
            return;
        }
        let o = crate::occupation::get();
        let day = clock::day_index(self.hour);
        let p = if wave { o.num("clean", "wave_man_p") } else { o.num("inspection", "man_taken_p") };
        let list = if self.people.list_given { get().num("list", "man_taken_mul") } else { 1.0 };
        for i in 0..self.people.flats.len() {
            let n = &self.people.flats[i];
            if n.man_here() && self.people_roll(n.id, 12, day ^ (self.occ.waves << 8)) < (p * list).min(1.0) {
                self.neighbour_taken(i, self.hour, "搜楼的时候");
            }
        }
    }

    /// The occupier asks the residents' committees for lists of who lives
    /// where. The unit head hands the stairwell's over, or does not.
    fn unit_head_list(&mut self, morning: u32, day: u32) {
        let t = get();
        if self.people.list_given || morning as f32 != t.num("list", "asked_day") {
            return;
        }
        let Some(h) = self.people.flats.iter().position(|n| n.unit_head && n.at_home()) else { return };
        let n = &self.people.flats[h];
        let p = if n.stance == Stance::Helper { t.num("list", "helper_gives_p") } else { t.num("list", "gives_p") };
        if self.people_roll(n.id, 13, day) < p {
            self.people.list_given = true;
            let zh = n.name_zh.clone();
            // You are on it: a man of fighting age the office did not have.
            if self.profile.male && (18..=60).contains(&self.profile.age) {
                self.add_suspicion_raw(t.num("list", "man_suspicion"));
                self.people.reported_suspicion += t.num("list", "man_suspicion");
            }
            self.people.news += 1;
            self.say(
                &format!("{zh}把单元里各家住了谁、几口人、有没有男人，抄了一张单子交给了军管处。"),
                "The unit head has handed the stairwell's list of residents to the commandant's office: who lives where, how many, which flats have men.",
            );
        }
    }

    /// Informers report what they have on you, a morning at a time: nights out
    /// in the curfew, shots, help given, no slip after the deadline, a flat
    /// left empty. Each thing seen is told or let go, at the same odds; what
    /// no informer at home saw is lost. They weigh the men in the stairwell too.
    fn informers_report(&mut self, now: f32, day: u32) {
        let t = get();
        let o = crate::occupation::get();
        let report_p = t.num("reports", "report_p");
        let informers: Vec<usize> = (0..self.people.flats.len()).filter(|&i| self.people.flats[i].reports()).collect();
        let curfew = std::mem::take(&mut self.people.seen_curfew);
        let shots = std::mem::take(&mut self.people.heard_shots);
        let helping = self.people.known_helping >= t.num("reports", "helping_at");
        if helping {
            self.people.known_helping = 0.0;
        }
        let unregistered = std::mem::take(&mut self.people.seen_unregistered);
        let empty_h = self.people.empty_since.map(|s| now - s).unwrap_or(0.0);
        for &i in &informers {
            let id = self.people.flats[i].id;
            let mut amount = 0.0;
            let mut what_zh = Vec::new();
            // One you have helped thinks twice about you.
            let p = report_p * if self.people.flats[i].helped > 0 { t.num("reports", "helped_mul") } else { 1.0 };
            let told = |sim: &Self, what: u32| sim.people_roll(id, what, day) < p;
            if (0..curfew).any(|k| told(self, 0x100 + k)) {
                amount += t.num("reports", "curfew");
                what_zh.push("宵禁时出过门");
            }
            if shots > 0 && told(self, 18) {
                amount += t.num("reports", "shots");
                what_zh.push("楼里响过枪");
            }
            if helping && told(self, 19) {
                amount += t.num("reports", "helping");
                what_zh.push("到处帮人");
            }
            if unregistered && told(self, 21) {
                amount += t.num("reports", "unregistered");
                what_zh.push("没去登记");
            }
            let report_empty = !self.people.empty_reported
                && empty_h >= t.num("reports", "empty_days") * 24.0
                && self.people_roll(id, 22, day) < t.num("reports", "empty_p_day");
            if report_empty {
                self.people.empty_reported = true;
                what_zh.push("家里一直没人");
                if let Some(home) = self.home_index() {
                    let found = !self.interiors[home].hidden.is_empty() && self.people_roll(id, 15, day) < o.num("inspection", "cache_found_p");
                    self.searched_while_away(home, found, "有人报告你家没人，当兵的来过", crate::survival::Inspect::Visit);
                }
            }
            if amount > 0.0 {
                self.add_suspicion_raw(amount);
                self.people.reported_suspicion += amount;
            }
            if !what_zh.is_empty() {
                self.people.reports += 1;
                // A neighbour who trusts you may tell you who it was.
                let tell = (0..self.people.flats.len())
                    .find(|&j| j != i && self.people.flats[j].at_home() && !self.people.flats[j].reports() && self.people.flats[j].trust >= t.num("trust", "tell_at"));
                if let (Some(j), true) = (tell, self.at_home_now()) {
                    let (who, teller) = (self.people.flats[i].name_zh.clone(), self.people.flats[j].name_zh.clone());
                    self.knock(
                        &format!("{teller}悄悄来敲门：{who}去军管处说你了（{}）。小心点。", what_zh.join("、")),
                        "A neighbour knocks quietly: someone in the stairwell has been to the commandant's office about you. Be careful.",
                    );
                }
            }
        }
        // The men in the stairwell: each weighed once; told, they are visited,
        // and the visit takes a man at the odds a search does.
        if !informers.is_empty() {
            for j in 0..self.people.flats.len() {
                if informers.contains(&j) || !self.people.flats[j].man_here() || self.people.flats[j].weighed {
                    continue;
                }
                self.people.flats[j].weighed = true;
                let who = self.people.flats[j].id;
                let told = informers.iter().any(|&i| self.people_roll(self.people.flats[i].id, 0x200 + who, day) < report_p);
                if told && self.people_roll(who, 16, day) < o.num("inspection", "man_taken_p") {
                    self.neighbour_taken(j, now, "有人去举报了");
                }
            }
        }
    }

    /// Neighbours who trust you share when you have run out.
    fn neighbours_give(&mut self, day: u32) {
        let t = get();
        if !self.at_home_now() || self.food_days() >= t.num("trust", "gift_when_food_days") {
            return;
        }
        let giver = (0..self.people.flats.len()).find(|&i| {
            let n = &self.people.flats[i];
            n.at_home() && n.stance != Stance::Informer && n.trust >= t.num("trust", "gift_at") && n.food_days >= t.num("trust", "gift_keeps_days") + 1.0
        });
        if let Some(i) = giver {
            let id = self.people.flats[i].id;
            if self.people_roll(id, 17, day) >= t.num("trust", "gift_p_day") {
                return;
            }
            let n = &mut self.people.flats[i];
            n.food_days -= 1.0;
            n.gave += 1;
            let zh = n.name_zh.clone();
            self.inv.food += 1;
            self.people.received += 1;
            self.knock(&format!("{zh}端来一碗吃的：「我们家还有，先垫垫。」"), "A neighbour brings you something to eat.");
        }
    }

    /// Each tick: whether your flat stands empty, what the stairwell sees and
    /// hears of you, knocks to ask for help, and warnings of searches.
    pub(crate) fn step_people(&mut self, _out: &mut TickOutput) {
        if !self.assault_over {
            return;
        }
        self.deal_people();
        let t = get();
        let day = clock::day_index(self.hour);
        let home = self.home_index();
        let in_home = self.at_home_now();
        if in_home {
            self.people.empty_since = None;
            self.people.empty_reported = false;
        } else if self.people.empty_since.is_none() {
            self.people.empty_since = Some(self.hour);
        }
        // Out in the curfew, near the building: seen from the windows.
        if self.curfew_now() && self.active_interior.is_none() && self.people.curfew_day != Some(day) {
            let near = home.is_some_and(|h| self.interiors[h].front_door.outside.dist(self.player_at) <= t.num("reports", "seen_m"));
            if near {
                self.people.curfew_day = Some(day);
                self.people.seen_curfew += 1;
            }
        }
        // No slip after the deadline: the stairwell knows who went and who did not.
        if self.occ.deadline_passed && !self.occ.slip && !self.people.unregistered_noted {
            self.people.unregistered_noted = true;
            self.people.seen_unregistered = true;
        }
        // Shots in or by the building.
        if self.gunfire_heard() && self.people.shots_day != Some(day) {
            let near = home.is_some_and(|h| self.interiors[h].front_door.outside.dist(self.player_at) <= t.num("reports", "seen_m"));
            if near || in_home {
                self.people.shots_day = Some(day);
                self.people.heard_shots += 1;
            }
        }
        if !in_home {
            return;
        }
        // Someone at the door asking, by day.
        let tod = clock::time_of_day(self.hour);
        if (t.num("asks", "from_hour")..t.num("asks", "to_hour")).contains(&tod) {
            if let Some(i) = self.people.flats.iter().position(|n| n.asking.is_some() && n.at_home() && n.talked_day != Some(day)) {
                let n = &mut self.people.flats[i];
                n.talked_day = Some(day);
                let (zh, floor, need, woman) = (n.name_zh.clone(), n.floor, n.asking.unwrap_or(Need::Food), n.woman);
                let what = match need {
                    Need::Food => "家里没吃的了，能不能匀一点",
                    Need::Coal => "屋里冷得待不住了，能不能给点煤",
                };
                self.knock(
                    &format!("{zh}下楼来敲门：{what}？（上 {} 楼找{}，按 E）", floor + 1, if woman { "她" } else { "他" }),
                    "A neighbour knocks to ask for help (go up and press E).",
                );
            }
        }
        // Warnings: a search wave coming to the building, or men on their way
        // to your door, from a neighbour who trusts you.
        let Some(h) = home else { return };
        let lead_h = t.num("warn", "lead_min") / 60.0;
        let warner = (0..self.people.flats.len()).find(|&i| {
            let n = &self.people.flats[i];
            n.at_home() && !n.reports() && n.trust >= t.num("trust", "warn_at")
        });
        let Some(w) = warner else { return };
        // Whether they hear of it in time and come down: once for each search,
        // at the same odds.
        let wid = self.people.flats[w].id;
        let warns = |sim: &Self, at: f32, what: u32| sim.people_roll(wid, what, (at * 60.0) as u32) < t.num("warn", "warn_p");
        let wave = self.occ.wave_at.get(h).copied().flatten();
        if let Some(at) = wave {
            if self.people.warned_wave != Some(at) && self.hour >= at - lead_h && self.hour < at {
                self.people.warned_wave = Some(at);
                if warns(self, at, 24) {
                    self.people.warnings += 1;
                    let zh = self.people.flats[w].name_zh.clone();
                    self.knock(&format!("{zh}在门外压低声音：当兵的在这条街挨家搜，快到咱们楼了！"), "A neighbour at the door, low: soldiers are searching the street flat by flat, almost at our building.");
                }
            }
        }
        if let Some(at) = self.visit_at {
            if self.people.warned_visit != Some(at) && self.hour >= at - lead_h && self.hour < at {
                self.people.warned_visit = Some(at);
                if warns(self, at, 25) {
                    self.people.warnings += 1;
                    let zh = self.people.flats[w].name_zh.clone();
                    self.knock(&format!("{zh}在门外压低声音：楼下停了辆车，有人拿着单子问你住哪家！"), "A neighbour at the door, low: a car downstairs, men with a list asking which flat is yours.");
                }
            }
        }
    }

    /// Back from being taken: those who were not close to you keep away now.
    pub(crate) fn people_after_your_detention(&mut self) {
        let mul = get().num("trust", "after_your_detention_mul");
        for n in &mut self.people.flats {
            if n.stance != Stance::Helper {
                n.trust *= mul;
            }
        }
    }

    /// What you can give a neighbour now, for what they asked or need.
    pub(crate) fn can_give(&self, n: &Neighbour) -> Option<Need> {
        let t = get();
        let want = n.asking.or_else(|| {
            if n.household.old() && n.heat_days < 1.0 {
                Some(Need::Coal)
            } else if n.food_days < t.num("asks", "food_below_days") + 1.0 {
                Some(Need::Food)
            } else {
                None
            }
        })?;
        match want {
            Need::Food if self.inv.food > 0 => Some(Need::Food),
            Need::Coal if self.inv.coal >= t.num("asks", "coal_per_give") as u32 => Some(Need::Coal),
            _ => None,
        }
    }

    /// Give a neighbour what they need: a ration, or coal. The bots and the
    /// passing days use this; on foot it is E at their flat.
    pub fn help_neighbour(&mut self, i: usize) -> bool {
        let t = get();
        let Some(n) = self.people.flats.get(i) else { return false };
        if !n.at_home() {
            return false;
        }
        let Some(need) = self.can_give(n) else { return false };
        let coal = t.num("asks", "coal_per_give") as u32;
        match need {
            Need::Food => self.inv.food -= 1,
            Need::Coal => self.inv.coal -= coal,
        }
        let n = &mut self.people.flats[i];
        match need {
            Need::Food => n.food_days += t.num("asks", "food_days_per_ration"),
            Need::Coal => n.heat_days += t.num("asks", "heat_days_per_give"),
        }
        n.asking = None;
        n.helped += 1;
        n.trust = (n.trust + t.num("trust", "per_help")).min(1.0);
        self.people.given += 1;
        self.people.known_helping += 1.0;
        true
    }

    pub(crate) fn visit_only(&mut self, i: usize) {
        let t = get();
        let day = clock::day_index(self.hour);
        let n = self.people.flats[i].clone();
        let first_today = n.talked_day != Some(day);
        let f = &mut self.people.flats[i];
        if first_today {
            f.talked_day = Some(day);
            f.trust = (f.trust + t.num("trust", "per_talk")).min(1.0);
        }
        let line = talk(&self.people.flats[i], self.people.list_given);
        self.say(&format!("{}：{line}", n.name_zh), &format!("{}: they talk a while.", n.name_en));
    }

    /// E by a neighbour in their flat: give what they need if you have it, find
    /// the dead, or talk.
    pub(crate) fn step_people_here(&mut self, i_idx: usize, pf: u8, pat: P2, input: &SimInput) -> bool {
        if !self.assault_over || Some(i_idx) != self.home_index() || pf == 0 {
            return false;
        }
        let near = (0..self.people.flats.len()).find(|&i| {
            let n = &self.people.flats[i];
            n.floor == pf && !self.district.away(n.id) && matches!(n.fate, Fate::Home | Fate::Dead) && self.neighbour_at(n).is_some_and(|p| p.dist(pat) <= 2.3)
        });
        let Some(i) = near else { return false };
        let n = self.people.flats[i].clone();
        if n.fate == Fate::Dead {
            if input.interact_just_pressed && !n.found {
                self.people.flats[i].found = true;
                self.people.news += 1;
                self.say(&format!("{}没了，身子早凉了。屋里和外面一样冷。", n.name_zh), &format!("{} is dead, long cold. The flat is as cold as the street.", n.name_en));
                return true;
            }
            self.prompt = if n.found { format!("{}的家：人已经走了", n.name_zh) } else { format!("按 E：看看{}", n.name_zh) };
            return true;
        }
        let give = self.can_give(&n);
        if input.interact_just_pressed {
            if give.is_some() && self.help_neighbour(i) {
                let what = if give == Some(Need::Food) { "一份吃的" } else { "几块煤" };
                self.say(&format!("你给了{}{what}。{}", n.name_zh, thanks(&n)), &format!("You give {} what they need.", n.name_en));
                return true;
            }
            self.visit_only(i);
             return true;
        }
        self.prompt = match (give, n.asking) {
            (Some(Need::Food), _) => format!("按 E：给{}一份吃的（还剩 {:.0} 天的）", n.name_zh, n.food_days),
            (Some(Need::Coal), _) => format!("按 E：给{}几块煤（屋里没火了）", n.name_zh),
            (None, Some(Need::Food)) => format!("{}那边没吃的了，你也没有可给的（按 E 说说话）", n.name_zh),
            (None, Some(Need::Coal)) => format!("{}那边没煤了，你的煤也不够（按 E 说说话）", n.name_zh),
            (None, None) => format!("按 E：跟{}说说话", n.name_zh),
        };
        true
    }

    /// A floor's things belong to whoever lives there.
    pub(crate) fn floor_is_lived_in(&self, i_idx: usize, pf: u8, at: P2) -> Option<String> {
        if !self.assault_over || Some(i_idx) != self.home_index() || pf == 0 {
            return None;
        }
        let intr = &self.interiors[i_idx];
        let (lu, _) = intr.to_local(at);
        let side = if lu < 0.0 { -1 } else { 1 };
        let per_floor = get().num("building", "flats_per_floor") as i8;
        self.people
            .flats
            .iter()
            .find(|n| n.floor == pf && n.at_home() && (per_floor <= 1 || n.side == side))
            .map(|n| n.name_zh.clone())
    }
}

fn name(h: Household, woman: bool, s: &str, p: &str) -> (String, String) {
    match (h, woman) {
        (Household::OldAlone, true) => (format!("{s}奶奶"), format!("Granny {p}")),
        (Household::OldAlone, false) => (format!("{s}大爷"), format!("Old {p}")),
        (Household::OldCouple, _) => (format!("{s}大爷老两口"), format!("the old {p}s")),
        (Household::Family, true) => (format!("{s}姐一家"), format!("the {p} family")),
        (Household::Family, false) => (format!("{s}哥一家"), format!("the {p} family")),
        (Household::Couple, true) => (format!("{s}姐两口子"), format!("the {p}s")),
        (Household::Couple, false) => (format!("{s}哥两口子"), format!("the {p}s")),
        (Household::Single, _) => (format!("小{s}"), format!("young {p}")),
        (Household::Empty, _) => (format!("{s}家（没人住）"), format!("the {p} flat (empty)")),
    }
}

fn thanks(n: &Neighbour) -> &'static str {
    if n.household.old() {
        "「好孩子，好孩子……」"
    } else {
        "「这份情我们记着。」"
    }
}

fn talk(n: &Neighbour, list_given: bool) -> &'static str {
    if n.man_taken {
        return "他被带走以后，一点消息都没有。军管处说不知道。";
    }
    if n.household.old() && n.heat_days <= 0.0 {
        return "屋里的水都冻上了，我裹着两床被子坐着。";
    }
    if n.unit_head && list_given {
        return "他们要的单子，我不给，他们就去找别人要。你别怪我。";
    }
    match n.stance {
        Stance::Helper if n.trust >= 0.5 => "有事就上来敲门，夜里也行。楼里的人得互相照应。",
        Stance::Helper => "听说文化街早上又有人摆摊了，就是贵。",
        Stance::Informer => "你最近老往外跑啊？现在外头乱，少走动。",
        Stance::Quiet if n.trust >= 0.4 => "前两天街口那个检查站换人了，查得更严。",
        Stance::Quiet => "嗯。挺好的。没什么事。",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::forces::Forces;
    use crate::interior::InteriorKind;
    use crate::routine::{Routine, Stop};
    use crate::walk::Ground;

    fn world() -> (City, Ground, Forces) {
        let (city, _) = crate::load_heihe().unwrap();
        let ground = Ground::new_with_interiors(&city, &WorldSim::new(&city).interiors);
        let forces = Forces::from_json(&std::fs::read_to_string(crate::data_dir().join("russia/forces.json")).unwrap()).unwrap();
        (city, ground, forces)
    }

    /// 10:00 on occupation day `day`, at home by the stove, nothing due.
    fn at_home(city: &City, ground: &Ground, forces: &Forces, seed: u64, day: f32) -> WorldSim {
        let mut sim = WorldSim::with_seed(city, seed);
        sim.hour = DAWN_HOUR + day * 24.0 + 3.0;
        sim.mornings = 1 + day as u32;
        sim.dawn_survived = true;
        sim.assault_over = true;
        sim.order_posted = true;
        sim.spawn_wait = 1.0e6;
        for i in 0..sim.interiors.len() {
            sim.mark_swept(i);
        }
        let home = sim.home_index().unwrap();
        sim.player_at = sim.interiors[home].stove_at.unwrap();
        sim.player_floor = 0;
        sim.tick(city, ground, forces, &SimInput::default(), 0.05);
        sim.squads.clear();
        assert_eq!(sim.active_interior, Some(home));
        assert!(sim.people.dealt);
        sim
    }

    /// Everyone in the stairwell made the same: one kind of household, one stance.
    fn all(sim: &mut WorldSim, h: Household, stance: Stance, trust: f32) {
        for n in &mut sim.people.flats {
            n.household = h;
            n.fate = Fate::Home;
            n.stance = stance;
            n.trust = trust;
            n.turned = false;
            n.food_days = 30.0;
            n.heat_days = 30.0;
        }
    }

    #[test]
    fn the_flats_above_yours_are_dealt_from_the_seed() {
        let (city, ground, forces) = world();
        let mut kinds = std::collections::HashSet::new();
        let mut informers = 0;
        for seed in 0..40u64 {
            let a = at_home(&city, &ground, &forces, seed, 3.0);
            let b = at_home(&city, &ground, &forces, seed, 3.0);
            let home = a.home_index().unwrap();
            let floors = a.interiors[home].num_floors as usize;
            assert_eq!(a.people.flats.len(), (floors - 1) * 2, "two flats a floor above yours");
            for (x, y) in a.people.flats.iter().zip(&b.people.flats) {
                assert_eq!((x.household, x.stance, &x.name_zh), (y.household, y.stance, &y.name_zh), "the same seed, the same stairwell");
                assert!(x.floor >= 1);
                assert_eq!(x.household == Household::Empty, x.fate == Fate::Away);
                kinds.insert(x.household);
            }
            let heads: Vec<_> = a.people.flats.iter().filter(|n| n.unit_head).collect();
            let lived_in = a.people.flats.iter().any(|n| n.at_home());
            assert_eq!(heads.len(), lived_in as usize, "one unit head where anyone lives");
            let any_old = a.people.flats.iter().any(|n| n.at_home() && n.household.old());
            assert!(heads.iter().all(|n| n.at_home() && (n.household.old() || !any_old)), "an old household keeps the list if there is one");
            informers += a.people.flats.iter().filter(|n| n.stance == Stance::Informer && n.at_home()).count();
            let names: std::collections::HashSet<_> = a.people.flats.iter().map(|n| n.name_zh.clone()).collect();
            assert_eq!(names.len(), a.people.flats.len(), "a name each");
        }
        assert_eq!(kinds.len(), Household::ALL.len(), "every kind of household turns up");
        assert!(informers > 0, "some stairwells have someone who reports");
    }

    #[test]
    fn an_old_neighbour_alone_in_the_cold_dies_unless_someone_brings_heat() {
        let (city, ground, forces) = world();
        let mut died = 0;
        let mut died_helped = 0;
        for seed in 0..10u64 {
            for help in [false, true] {
                let mut sim = at_home(&city, &ground, &forces, seed, 3.0);
                all(&mut sim, Household::OldAlone, Stance::Quiet, 0.3);
                sim.people.flats[0].heat_days = 0.0;
                sim.inv.coal = 10_000;
                sim.inv.food = 0;
                // Four January weeks.
                for m in 5..33 {
                    sim.people_morning(m);
                    if help {
                        sim.help_neighbour(0);
                    }
                }
                let dead = sim.people.flats[0].fate == Fate::Dead;
                if help {
                    died_helped += dead as u32;
                } else {
                    died += dead as u32;
                }
            }
        }
        assert!(died >= 8, "left in the cold, {died} of 10 died");
        // Helped, only the background rate is left (about 2.6% a month).
        assert!(died_helped <= 1, "brought coal every day, {died_helped} of 10 died");
    }

    #[test]
    fn an_old_neighbour_with_no_fuel_asks_for_coal_before_food() {
        let (city, ground, forces) = world();
        let mut sim = at_home(&city, &ground, &forces, 6, 5.0);
        all(&mut sim, Household::OldAlone, Stance::Quiet, 0.2);
        sim.people.flats[0].heat_days = 0.0;
        sim.people.flats[0].food_days = 1.5;
        sim.people.flats[1].food_days = 1.5;
        sim.people_morning(7);
        assert_eq!(sim.people.flats[0].asking, Some(Need::Coal), "the cold kills first");
        assert_eq!(sim.people.flats[1].asking, Some(Need::Food), "with fuel, food");
        sim.inv.coal = 10;
        sim.inv.food = 10;
        assert!(sim.help_neighbour(0));
        assert_eq!(sim.inv.coal, 10 - get().num("asks", "coal_per_give") as u32);
        assert_eq!(sim.inv.food, 10, "coal, not food");
    }

    #[test]
    fn a_neighbour_who_trusts_you_warns_of_a_search_on_its_way() {
        let (city, ground, forces) = world();
        let tries = 24;
        for (stance, trust, can) in [(Stance::Helper, 0.9, true), (Stance::Quiet, 0.05, false), (Stance::Informer, 0.9, false)] {
            let mut warned = 0;
            for seed in 0..tries {
                let mut sim = at_home(&city, &ground, &forces, seed, 8.0);
                all(&mut sim, Household::Couple, stance, trust);
                let h = sim.home_index().unwrap();
                sim.size_waves();
                sim.occ.wave_at[h] = Some(sim.hour + 0.2);
                let before = sim.people.knocks;
                for _ in 0..20 {
                    sim.squads.clear();
                    sim.tick(&city, &ground, &forces, &SimInput::default(), 0.2);
                }
                assert_eq!(sim.people.knocks > before, sim.people.warnings > 0, "a warning is a knock");
                assert!(sim.people.warnings <= 1, "once for each search");
                warned += (sim.people.warnings > 0) as u32;
            }
            let share = warned as f32 / tries as f32;
            if can {
                let p = get().num("warn", "warn_p");
                assert!((share - p).abs() < 0.25, "{stance:?} warned {warned} of {tries}, against {p}");
            } else {
                assert_eq!(warned, 0, "{stance:?} at trust {trust} never warns");
            }
        }
    }

    #[test]
    fn an_informer_reports_a_flat_left_empty_and_soldiers_go_through_it() {
        let (city, ground, forces) = world();
        let mut sim = at_home(&city, &ground, &forces, 3, 5.0);
        all(&mut sim, Household::Couple, Stance::Informer, 0.1);
        let home = sim.home_index().unwrap();
        sim.interiors[home].stash.food = 20;
        // Away in the basement shelter from now on.
        let shelter = sim.interiors.iter().position(|i| i.kind == InteriorKind::BasementShelter).unwrap();
        sim.player_at = sim.interiors[shelter].stove_at.unwrap();
        sim.active_interior = Some(shelter);
        sim.cutaway_interior = Some(shelter);
        sim.tick(&city, &ground, &forces, &SimInput::default(), 0.05);
        assert!(sim.people.empty_since.is_some());
        let mut m = 6;
        while !sim.people.empty_reported && m < 60 {
            sim.hour = DAWN_HOUR + (m - 1) as f32 * 24.0 + 3.0;
            sim.people_morning(m);
            m += 1;
        }
        assert!(sim.people.empty_reported, "reported within two months");
        assert!(m as f32 - 6.0 >= get().num("reports", "empty_days"), "not before the flat had been empty for days");
        assert!(sim.interiors[home].stash.food < 20, "they went through it");
        assert!(sim.people.reports > 0);
    }

    #[test]
    fn nights_out_in_the_curfew_by_the_building_are_seen_and_told_at_the_informers_odds() {
        let (city, ground, forces) = world();
        let tries = 60u64;
        let (mut told, mut told_helped) = (0, 0);
        for seed in 0..tries {
            for helped in [false, true] {
                let mut sim = at_home(&city, &ground, &forces, seed, 6.0);
                all(&mut sim, Household::Couple, Stance::Quiet, 0.1);
                sim.people.flats[0].stance = Stance::Informer;
                sim.people.flats[0].helped = helped as u32;
                let home = sim.home_index().unwrap();
                // 23:00, a few steps outside the door.
                sim.hour = DAWN_HOUR + 6.0 * 24.0 + 16.0;
                sim.player_at = sim.interiors[home].front_door.outside;
                sim.active_interior = None;
                sim.cutaway_interior = None;
                sim.squads.clear();
                sim.tick(&city, &ground, &forces, &SimInput::default(), 0.05);
                sim.squads.clear();
                assert!(sim.active_interior.is_none());
                assert_eq!(sim.people.seen_curfew, 1, "seen from the windows");
                let before = sim.suspicion;
                sim.people_morning(8);
                assert_eq!(sim.people.seen_curfew, 0, "told or let go by the next morning");
                let rose = sim.suspicion >= before + get().num("reports", "curfew") - 0.01;
                assert_eq!(rose, sim.people.reports > 0);
                if helped {
                    told_helped += rose as u32;
                } else {
                    told += rose as u32;
                }
            }
        }
        let p = get().num("reports", "report_p");
        let share = told as f32 / tries as f32;
        assert!((share - p).abs() < 0.13, "told {told} of {tries}, against {p}");
        assert!(told_helped < told, "one you have helped tells less: {told_helped} against {told}");
    }

    #[test]
    fn each_man_in_the_stairwell_is_weighed_by_the_informers_once() {
        let (city, ground, forces) = world();
        let mut sim = at_home(&city, &ground, &forces, 11, 6.0);
        all(&mut sim, Household::Couple, Stance::Quiet, 0.2);
        sim.people.flats[0].stance = Stance::Informer;
        sim.people_morning(8);
        let others = &sim.people.flats[1..];
        assert!(others.iter().all(|n| n.weighed || !n.has_man()), "every man weighed on the first morning");
        assert!(!sim.people.flats[0].weighed, "not themselves");
        let taken = sim.people.taken;
        for m in 9..40 {
            sim.people_morning(m);
        }
        // Only the background rate after that: rarely anyone in a month.
        assert!(sim.people.taken <= taken + 1);
    }

    #[test]
    fn e_by_a_neighbour_in_need_gives_them_a_ration() {
        let (city, ground, forces) = world();
        let mut sim = at_home(&city, &ground, &forces, 2, 5.0);
        all(&mut sim, Household::OldAlone, Stance::Quiet, 0.2);
        sim.people.flats[0].food_days = 0.5;
        sim.people.flats[0].asking = Some(Need::Food);
        sim.inv.food = 3;
        let n = sim.people.flats[0].clone();
        let at = sim.neighbour_at(&n).unwrap();
        sim.player_floor = n.floor;
        sim.player_at = at.add(P2::new(0.4, 0.0));
        sim.squads.clear();
        sim.tick(&city, &ground, &forces, &SimInput::default(), 0.05);
        assert!(sim.prompt.contains(&n.name_zh), "prompt: {}", sim.prompt);
        sim.squads.clear();
        sim.tick(&city, &ground, &forces, &SimInput { interact_just_pressed: true, ..Default::default() }, 0.05);
        assert_eq!(sim.inv.food, 2);
        let after = &sim.people.flats[0];
        assert!((after.food_days - 0.5 - get().num("asks", "food_days_per_ration")).abs() < 1e-4);
        assert!(after.asking.is_none() && after.helped == 1);
        assert!(after.trust > 0.2);
        assert_eq!(sim.people.given, 1);
    }

    #[test]
    fn a_neighbour_at_the_door_stops_the_days_passing() {
        let (city, ground, forces) = world();
        let mut sim = at_home(&city, &ground, &forces, 5, 5.0);
        all(&mut sim, Household::OldAlone, Stance::Quiet, 0.3);
        sim.people.flats[0].food_days = 2.5;
        sim.inv.food = 50;
        sim.inv.water = 50;
        sim.inv.coal = 200;
        let r = Routine::default();
        let mut stops = Vec::new();
        for _ in 0..12 {
            let p = sim.pass_time(&city, &ground, &forces, &r, 48.0);
            stops.push(p.stop);
            if p.stop == Stop::Knock {
                break;
            }
        }
        assert_eq!(stops.last(), Some(&Stop::Knock), "{stops:?}");
        let tod = clock::time_of_day(sim.hour);
        assert!((get().num("asks", "from_hour")..get().num("asks", "to_hour")).contains(&tod), "by day, at {tod}");
    }

    #[test]
    fn a_search_of_the_building_takes_its_men_at_the_odds_you_face() {
        let (city, ground, forces) = world();
        let (mut men, mut taken) = (0, 0);
        for seed in 0..60u64 {
            let mut sim = at_home(&city, &ground, &forces, seed, 6.0);
            all(&mut sim, Household::Couple, Stance::Quiet, 0.2);
            men += sim.people.flats.len();
            sim.occ.waves = seed as u32;
            sim.people_searched(true);
            taken += sim.people.flats.iter().filter(|n| n.man_taken).count();
        }
        let p = taken as f32 / men as f32;
        let want = crate::occupation::get().num("clean", "wave_man_p");
        assert!((p - want).abs() < want * 0.5 + 0.02, "taken {taken} of {men} men: {p} against {want}");
    }

    #[test]
    fn an_old_save_is_dealt_its_neighbours() {
        let (city, ground, forces) = world();
        let sim = at_home(&city, &ground, &forces, 9, 4.0);
        let mut v = serde_json::to_value(&sim).unwrap();
        v.as_object_mut().unwrap().remove("people");
        let mut back: WorldSim = serde_json::from_value(v).unwrap();
        assert!(!back.people.dealt);
        back.squads.clear();
        back.tick(&city, &ground, &forces, &SimInput::default(), 0.05);
        assert!(back.people.dealt);
        let names = |s: &WorldSim| s.people.flats.iter().map(|n| n.name_zh.clone()).collect::<Vec<_>>();
        assert_eq!(names(&back), names(&sim), "dealt the same from the seed");
    }

    #[test]
    fn every_number_in_the_table_says_where_it_comes_from() {
        let src = std::fs::read_to_string(crate::data_dir().join("people.json")).unwrap();
        assert!(!src.contains("DRAFT"), "a number still marked DRAFT");
        fn walk(v: &serde_json::Value, path: &str, n: &mut usize) {
            match v {
                serde_json::Value::Object(m) => {
                    for (k, x) in m {
                        if let Some(stem) = k.strip_suffix("_basis") {
                            let b = x.as_str().unwrap_or("");
                            assert!(["reported", "derived", "play"].contains(&b), "{path}/{k} = {b}");
                            assert!(m.contains_key(&format!("{stem}_src")), "{path}/{stem} has a basis but no source");
                            *n += 1;
                        } else if x.is_number() {
                            let stem = k.strip_suffix("_from").or_else(|| k.strip_suffix("_to")).unwrap_or(k);
                            assert!(m.contains_key(&format!("{stem}_basis")), "{path}/{k} has no basis");
                        }
                        walk(x, &format!("{path}/{k}"), n);
                    }
                }
                serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, path, n)),
                _ => {}
            }
        }
        let mut n = 0;
        walk(&get().root, "", &mut n);
        assert!(n > 40, "{n} sourced numbers");
    }
}
