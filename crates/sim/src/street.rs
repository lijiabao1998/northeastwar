//! Derived neighbourhood history. No new save fields or calls to the world RNG.
//! Doors are addressed by their stable index in the saved world.
use crate::{
    clock::day_index,
    geom::hash01,
    survival::{Pedestrian, WorldSim},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Front {
    pub day: u32,
    pub quarter: u8,
    pub year: u32,
    pub cared: bool,
    pub searched: bool,
    pub outage: bool,
    pub displaced: bool,
}

impl Front {
    pub fn read(s: &WorldSim, index: usize) -> Self {
        Self {
            day: day_index(s.hour).min(30),
            quarter: match crate::clock::date_of(s.hour).0 { 3..=5=>1, 6..=8=>2, 9..=11=>3, _=>0 },
            year: (day_index(s.hour)/365).min(3),
            cared: s.people.flats.iter().any(|n| n.at_home() && n.helped>0 && (n.id+index as u32)%5<n.helped.min(3)),

            searched: s.doors[index].searched,
            outage: s.blackout,
            displaced: s.alert_stage >= 2,
        }
    }
    /// Snow banks, ash bags and stacked split timber accumulate at different
    /// rates along a street. Values are monotone for a given doorway.
    pub fn layers(self, index: usize) -> usize {
        let seed = index as i64;
        [1, 3, 6, 11, 17, 24]
            .into_iter()
            .enumerate()
            .filter(|(j, d)| {
                self.day >= *d + (hash01(seed, 381 + *j as u32) * (*j + 1) as f32) as u32
            })
            .count()
    }
}

impl Pedestrian {
    pub fn hesitation(&self) -> f32 {
        0.18 + 1.36 * hash01(self.id as i64, 764)
    }
    pub fn pace(&self, running: bool) -> f32 {
        let trait_value = hash01(self.id as i64, 878);
        if running {
            2.81 + 1.31 * trait_value
        } else {
            0.88 + 0.57 * trait_value
        }
    }
    pub fn stride(&self, speed: f32) -> f32 {
        (0.95 + 0.42 * speed) * (0.91 + 0.18 * hash01(self.id as i64, 879))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::{from_bytes, to_bytes};
    #[test]
    fn neighbourhood_survives_outage_search_and_month_boundary() {
        let (city, _) = crate::load_heihe().unwrap();
        let mut town = WorldSim::with_seed(&city, 41);
        let snapshot = |s: &WorldSim| {
            (0..s.doors.len())
                .map(|i| {
                    let f = Front::read(s, i);
                    (f, f.layers(i))
                })
                .collect::<Vec<_>>()
        };
        let start = snapshot(&town);
        assert!(!start.is_empty());
        town.doors[0].searched = true;
        town.alert_stage = 2;
        town.blackout = true;
        assert_ne!(start[0], snapshot(&town)[0]);
        let mut previous = 0;
        for day in [0, 1, 3, 7, 14, 30, 90, 170, 261, 365, 1095] {
            town.hour = day as f32 * 24. + 13.;
            let saved = to_bytes(&town).unwrap();
            let loaded = from_bytes(&saved).unwrap();
            let sites = snapshot(&loaded);
            assert_eq!(snapshot(&town), sites);
            assert!(sites[0].0.searched && sites[0].0.outage && sites[0].0.displaced);
            let total = sites.iter().map(|(_, n)| n).sum::<usize>();
            eprintln!(
                "day {} / {} sites / {} layers / {} saved bytes",
                day + 1,
                sites.len(),
                total,
                saved.len()
            );
            assert!(total >= previous);
            previous = total;
        }
        assert_eq!(previous, 6 * town.doors.len());
    }
}
