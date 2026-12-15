//! Compact, non-pausing contextual strip. The panel stores a place key, not an index into a moving list.
use super::*;
use sim::district::{Place, Plan, Task, GOODS};
#[derive(Resource, Default)]
pub struct Desk {
    pub open: bool,
    pub block: bool,
    pub request: Option<Plan>,
    click: Option<usize>,
    place: Option<Place>,
    selected: usize,
    stock: bool,
    filled: [Option<Plan>; 8],
}
#[derive(Component)]
struct Board;
#[derive(Component)]
struct Label(usize);
#[derive(Component)]
struct Cell(usize);
const INK: Color = Color::srgb(0.94, 0.95, 0.93);
const MUTED: Color = Color::srgb(0.68, 0.78, 0.80);
const GOLD: Color = Color::srgb(1., 0.81, 0.47);
const IDLE: Color = Color::srgb(0.13, 0.205, 0.255);
const HOT: Color = Color::srgb(0.20, 0.36, 0.39);
const DISABLED: Color = Color::srgb(0.08, 0.125, 0.164);
const KEYS: [KeyCode; 9] = [
    KeyCode::F13,
    KeyCode::F14,
    KeyCode::F15,
    KeyCode::F16,
    KeyCode::F17,
    KeyCode::F18,
    KeyCode::F19,
    KeyCode::F20,
    KeyCode::F21,
];
fn caption(font: &Handle<Font>, index: usize, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(""),
        Label(index),
        TextFont {
            font: font.clone().into(),
            font_size: bevy::text::FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        Pickable::IGNORE,
    )
}
fn cell(row: &mut ChildSpawnerCommands, font: &Handle<Font>, idx: usize, w: f32) {
    let mut button = row.spawn((
        Cell(idx),
        Node {
            width: Val::Percent(w),
            height: Val::Px(43.),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(Val::Px(7.)),
            ..default()
        },
        BackgroundColor(IDLE),
    ));

    button.observe(move |ev: On<PointerClick>, mut board: ResMut<Desk>| {
        if ev.button == PointerButton::Primary {
            board.click = Some(idx)
        }
    });
    button.with_children(|c| {
        c.spawn((
            caption(font, idx, 15., INK),
            TextLayout::justify(Justify::Center),
        ));
    });
}
fn spawn(mut commands: Commands, assets: Res<AssetServer>) {
    let font = assets.load("fonts/NotoSansSC-VF.ttf");
    let row = || Node {
        width: Val::Percent(100.),
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    };
    commands
        .spawn((
            Board,
            GlobalZIndex(35),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(if phone() { 39. } else { 66. }),
                left: Val::Px(0.),
                width: Val::Px(374.),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.),
                padding: UiRect::all(Val::Px(10.)),
                border: UiRect::all(Val::Px(1.)),
                border_radius: BorderRadius::all(Val::Px(13.)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.037, 0.077, 0.115, 1.0)),
            BorderColor::all(Color::srgba(0.5, 0.68, 0.73, 0.66)),
        ))
        .with_children(|p| {
            p.spawn(row()).with_children(|r| {
                let mut nav = r.spawn(Node {
                    width: Val::Percent(55.),
                    height: Val::Px(43.),
                    align_items: AlignItems::Center,
                    ..default()
                });

                nav.observe(|ev: On<PointerClick>, mut board: ResMut<Desk>| {
                    if !phone() && ev.button == PointerButton::Primary {
                        board.click = Some(8)
                    }
                });
                nav.with_children(|c| {
                    c.spawn(caption(&font, 8, 16., GOLD));
                });
                cell(r, &font, 5, 22.);
                cell(r, &font, 6, 18.);
            });
            p.spawn(caption(&font, 9, 14., MUTED));
            p.spawn(row()).with_children(|r| {
                for j in 0..4 {
                    cell(r, &font, j, 23.8)
                }
            });
            p.spawn(row()).with_children(|r| {
                r.spawn((
                    caption(&font, 10, 13., MUTED),
                    Node {
                        max_width: Val::Percent(53.),
                        ..default()
                    },
                ));
                cell(r, &font, 4, 22.);
                cell(r, &font, 7, 22.);
            });
        });
}
fn phone() -> bool {
    false
}
pub fn install(app: &mut App) {
    app.init_resource::<Desk>()
        .add_systems(Startup, spawn)
        .add_systems(Update, read.before(step_play))
        .add_systems(Update, paint.after(step_play));
}
fn read(
    mut desk: ResMut<Desk>,
    mut q: ResMut<SpeedActionQueue>,
    keys: Res<ButtonInput<KeyCode>>,
    mut play: ResMut<PlayState>,
    screen: Res<MenuScreen>,
    tape: Res<take::Tape>,
    map: Option<Res<crate::map_ui::TacticalMap>>,
) {
    if !matches!(
        desk.request,
        Some(Plan {
            task: Task::Cancel,
            ..
        })
    ) {
        desk.request = None;
    }
    let click = desk
        .click
        .take()
        .or_else(|| KEYS.iter().position(|k| keys.just_pressed(*k)));
    let mut toggle = keys.just_pressed(KeyCode::F3);
    q.actions.retain(|a| {
        if matches!(a, SpeedAction::Life) {
            toggle = true;
            false
        } else {
            true
        }
    });
    let s = &play.sim;
    let visible = *screen == MenuScreen::Playing
        && play.started
        && !play.paused
        && !tape.active()
        && !s.passing
        && !s.sleeping
        && !s.dead
        && !map.is_some_and(|m| m.open)
        && !keys.just_pressed(KeyCode::F9)
        && !keys.just_pressed(KeyCode::KeyM);
    desk.block = desk.open || toggle;
    if !visible {
        if desk.open && s.errands().job.is_some() {
            desk.request = Some(Plan {
                place: Place::Road,
                task: Task::Cancel,
            });
        }
        desk.open = false;
        desk.place = None;
        return;
    }
    if toggle || desk.open && click == Some(6) {
        desk.open = !desk.open;
        if !desk.open && s.errands().job.is_some() {
            desk.request = Some(Plan {
                place: Place::Road,
                task: Task::Cancel,
            })
        }
        desk.place = None;
    } else if desk.open {
        if let Some(j) = click {
            if j < 4 && desk.stock {
                desk.selected = j;
            } else if (j == 8 || j == 5 && desk.filled[5].is_none()) && s.errands().job.is_none() {
                let choices = s.errands_here();
                desk.place = choices
                    .iter()
                    .position(|x| Some(x.key) == desk.place)
                    .map(|i| choices[(i + 1) % choices.len()].key);
            } else if j < 8 {
                desk.request = desk.filled[j];
            }
        }
    }
    if desk.block {
        play.click_cooldown = 0.18
    }
}
fn paint(
    play: Res<PlayState>,
    mut desk: ResMut<Desk>,
    mut panel: Single<(&mut Visibility, &mut Node), With<Board>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut labels: Query<(&Label, &mut Text)>,
    mut cells: Query<(&Cell, &mut BackgroundColor)>,
) {
    let (vis, node) = &mut *panel;
    let want = if desk.open {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if **vis != want {
        **vis = want;
    }
    if !desk.open {
        return;
    }
    let w = window.width();
    let width = if phone() {
        (w - 475.).clamp(300., 388.)
    } else {
        404.
    };
    let x = ((w - width) * 0.5 - if phone() { 33. } else { 0. }).max(2.);
    if node.left != Val::Px(x) {
        node.left = Val::Px(x);
        node.width = Val::Px(width)
    }
    let s = &play.sim;
    let spots = s.errands_here();
    let mut lines: [String; 11] = default();
    let mut filled = [None; 8];
    desk.stock = false;
    lines[6] = "收起".into();
    lines[8] = "街坊".into();
    lines[9] = "靠近柜子、货架或楼上的邻居".into();
    lines[10] = "走动可中断".into();
    let index = spots
        .iter()
        .position(|spot| Some(spot.key) == desk.place)
        .unwrap_or(0);
    if let Some(spot) = spots.get(index) {
        desk.place = Some(spot.key);
        lines[8] = spot.name.chars().take(11).collect();
        lines[9] = spot.note.clone();
        if spots.len() > 1 {
            lines[8] = format!("{} ›", spot.name.chars().take(8).collect::<String>());
            lines[5] = format!("{}/{}  ›", index + 1, spots.len())
        }
        if let Some(stock) = spot.stock {
            // Columns select the item. Transfer actions are separate, so tapping
            // the same column twice never takes an extra unit.
            for i in 0..4 {
                lines[i] = format!("{}\n{}  /  {}", GOODS[i], stock[i], s.basket()[i]);
            }
            desk.stock = true;
            let item = desk.selected;
            lines[9] = if matches!(spot.key, Place::Chiller(_)) {
                "冷柜 / 随身    点选物品，再取放".into()
            } else if spot.key == Place::Bicycle {
                format!("车筐 / 随身    {}", spot.note)
            } else {
                "存放 / 随身    点选物品，再取放".into()
            };
            lines[10] = format!("已选  {}  ·  走动中断", GOODS[item]);
            for (idx, t, name) in [
                (4, Task::Take(item as u8), "取一件"),
                (7, Task::Store(item as u8), "存一件"),
            ] {
                lines[idx] = name.into();
                if spot.permits(t, s.basket()) {
                    filled[idx] = Some(spot.plan(t))
                }
            }
        }
        for (i, &(t, name)) in spot.options.iter().enumerate() {
            let idx = if spot.stock.is_some() { 5 } else { i };

            lines[idx] = name.into();
            if idx < 8 {
                filled[idx] = Some(spot.plan(t))
            }
        }
    }
    if let Some(job) = s.errands().job {
        filled = [None; 8];
        desk.stock = false;
        filled[4] = Some(Plan {
            place: job.plan.place,
            task: Task::Cancel,
        });
        lines[..6].fill(String::new());
        lines[7].clear();
        let progress = (job.elapsed / job.plan.task.seconds()).clamp(0., 1.);
        lines[0] = match job.plan.task {
            Task::Take(_) => "取出",
            Task::Store(_) => "存入",
            Task::Sort => "分拣中",
            Task::Visit => "交谈",
            Task::Give => "送物",
            Task::Invite => "同行",
            Task::Part => "道别",
            Task::Unfold => "展开车",
            Task::Ride => "上车",
            Task::Park => "下车",
            Task::Cancel => "收手",
        }
        .into();
        if let Task::Store(i) | Task::Take(i) = job.plan.task {
            lines[1] = GOODS
                .get(i as usize)
                .copied()
                .unwrap_or_default()
                .to_owned();
        }
        lines[3] = format!("{:.0} %", 100. * progress);
        lines[4] = "中断".into();
        lines[10] = "移动或收起可中断".into();
    }
    let visible: [bool; 8] = std::array::from_fn(|i| !lines[i].is_empty());
    let progress = s
        .errands()
        .job
        .map(|j| (j.elapsed / j.plan.task.seconds()).clamp(0., 1.));
    desk.filled = filled;
    for (j, mut line) in &mut labels {
        if line.0 != lines[j.0] {
            line.0 = std::mem::take(&mut lines[j.0])
        }
    }
    for (index, mut bg) in &mut cells {
        let k = index.0;
        let target = if k < 4 && progress.is_some() {
            let lit = (progress.unwrap_or_default() * 4. - k as f32).clamp(0., 1.);
            Color::srgb(0.1 + lit * 0.11, 0.17 + lit * 0.23, 0.20 + lit * 0.21)
        } else if !visible[k] {
            Color::NONE
        } else if k < 4 && desk.stock {
            if k == desk.selected {
                Color::srgb(0.47, 0.30, 0.13)
            } else {
                IDLE
            }
        } else if filled[k].is_some() {
            HOT
        } else if k == 6 || k == 5 && spots.len() > 1 {
            IDLE
        } else {
            DISABLED
        };
        if bg.0 != target {
            bg.0 = target
        }
    }
}
