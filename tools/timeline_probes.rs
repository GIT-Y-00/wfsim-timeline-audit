// Loaded by formation_and_spread.rs in the audit worktree.
use super::*;

use crate::fight::debuffs::DebuffState;
use crate::fight::dot::RadialTick;
use crate::fight::procs::{drain_area_procs, settle_procs, DEPTH_PROC};
use crate::fight::scale::InstanceScale;
use crate::fight::target_state::{Body, TargetState};
use crate::fight::ticks::settle_crowd_ticks;
use crate::record::{Kind, Origin, Record};
use crate::rules::space::{Neighbours, Vec2};

#[derive(Clone, Copy, Debug)]
enum RadialScenario {
    ExpiredMagnetic,
    MagneticBreak,
    AcidShells,
}

struct RadialOutcome {
    kills: u32,
    overguard: f64,
    magnetic_break_damage: f64,
    receiver_events: Vec<(f64, Origin)>,
    bystander_events: Vec<(f64, Origin)>,
}

fn run_radial_receivers(scenario: RadialScenario, split: bool) -> RadialOutcome {
    let spectator = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    let max_overguard = match scenario {
        RadialScenario::ExpiredMagnetic => 10000.0,
        RadialScenario::MagneticBreak => 100.0,
        RadialScenario::AcidShells => 0.0,
    };
    let mut receiver = frail_target(TargetMode::InstantRespawn, 0.0, max_overguard);
    if !matches!(scenario, RadialScenario::AcidShells) {
        receiver.base_health = 1000.0;
    }

    let p = FightParams {
        foe: spectator.clone(),
        target_at: Vec2::new(-100.0, 0.0),
        others: [
            ("A", 0.0, spectator.clone()),
            ("B", 2.0, receiver),
            ("C", 4.0, spectator.clone()),
            ("D", -0.5, spectator),
        ]
        .into_iter()
        .map(|(id, x, params)| crate::formation::FoeSpec {
            id: id.into(),
            params,
            at: Vec2::new(x, 0.0),
            body_parts: mono_body(1.0),
        })
        .collect(),
        acid_shells: matches!(scenario, RadialScenario::AcidShells).then_some(
            crate::model::AcidShells {
                flat_damage: 450.0,
                health_fraction: 0.45,
                radius_m: 3.0,
            },
        ),
        ..flat_base()
    };
    let positions = p.body_positions();
    let near = Neighbours::build(&positions);
    let mut bodies: Vec<_> = positions
        .into_iter()
        .enumerate()
        .map(|(i, at)| Body {
            irradiate: Default::default(),
            state: TargetState::spawn(p.body(i).unwrap().params, at),
            debuffs: DebuffState::default(),
            fallen: false,
        })
        .collect();

    let mut windows = windows_for(&p);
    let mut gal = GalStacks::default();
    let mut arc = ArcRuntime::init(&p);
    let mut r = RunResult::default();
    let mut rec = Record::window(0.0, 2.0, 10_000, 0);
    let mut status_rng = Rng::new(7);
    let mut landing_rng = Rng::new(8);
    match scenario {
        RadialScenario::ExpiredMagnetic => {
            // The usual Toxin application path schedules a nonlethal tick at 1 s.
            let foe = p.body(2).unwrap().params;
            let b = &mut bodies[2];
            let mit = b.debuffs.mitigation(0.0, 1.0, 0.0, 1.0);
            settle_procs(
                &[DamageType::Toxin],
                Seat::WIELDER,
                0.0,
                2,
                InstanceScale {
                    native_source: None,
                    native_part: None,
                    mb_live: 10.0,
                    crit_multiplier: 1.0,
                    part_factor: 1.0,
                    landing: ProcLanding::default(),
                    attrition: 1.0,
                    xh_bracket: 1.0,
                    status_damage_live: 0.0,
                },
                &mut b.debuffs,
                &mut gal,
                &mut arc,
                &mut b.state,
                &p,
                &p,
                &mit,
                &mut r,
                &mut rec,
                &mut status_rng,
                foe,
                DEPTH_PROC,
            );
            b.debuffs.disrupt = vec![0.60; 10];
        }
        RadialScenario::MagneticBreak => {
            bodies[2].state.overguard = 10.0;
            bodies[2].debuffs.disrupt = vec![1.5; 10];
        }
        RadialScenario::AcidShells => {}
    }

    let radial = |at, base_damage| RadialTick {
        owner: Seat::WIELDER,
        dtype: DamageType::Electricity,
        at,
        base_damage,
        radius_m: 3.0,
        origin_part: 0,
        head_landing: 1.0,
        cause: u32::MAX,
    };
    let early_damage = if matches!(scenario, RadialScenario::AcidShells) {
        1000.0
    } else {
        20.0
    };
    bodies[1]
        .debuffs
        .radial_ticks
        .push(radial(0.25, early_damage));

    let mut advance = |bodies: &mut [Body], until| {
        settle_crowd_ticks(
            &mut windows,
            bodies,
            &mut gal,
            &mut arc,
            until,
            &p,
            &p,
            &mut r,
            &mut rec,
            &mut status_rng,
        );
        drain_area_procs(
            &mut windows,
            bodies,
            &p,
            &p,
            &near,
            &mut gal,
            &mut arc,
            &mut r,
            &mut rec,
            until,
            &mut landing_rng,
            &mut status_rng,
        );
    };
    if split {
        advance(&mut bodies, 0.5);
        if matches!(scenario, RadialScenario::MagneticBreak) {
            advance(&mut bodies, 0.5);
        }
    }
    if !matches!(scenario, RadialScenario::ExpiredMagnetic) {
        bodies[4].debuffs.radial_ticks.push(radial(0.75, 100_000.0));
    }
    advance(&mut bodies, 1.25);
    if matches!(scenario, RadialScenario::MagneticBreak) {
        advance(&mut bodies, 1.25);
    }

    let damage_events = |body| {
        rec.events()
            .iter()
            .filter_map(|e| match &e.kind {
                Kind::Damage(d) if e.subject == Some(body) => Some((e.t, d.origin)),
                _ => None,
            })
            .collect()
    };
    let result = RadialOutcome {
        kills: r.kills,
        overguard: bodies[2].state.overguard,
        magnetic_break_damage: r.sources.magnetic_break,
        receiver_events: damage_events(2),
        bystander_events: damage_events(3),
    };
    println!(
        "{scenario:?} split={split} kills={} B_overguard={} B_events={:?} C_events={:?}",
        result.kills, result.overguard, result.receiver_events, result.bystander_events
    );
    result
}

#[test]
fn audit_timeline_tl02_magnetic_expiry() {
    let wide = run_radial_receivers(RadialScenario::ExpiredMagnetic, false);
    let split = run_radial_receivers(RadialScenario::ExpiredMagnetic, true);
    assert_eq!(wide.overguard, 9_974.5);
    assert_eq!(split.overguard, 9_909.5);
    assert_eq!(
        wide.receiver_events,
        vec![(1.0, Origin::Status), (0.25, Origin::Status)]
    );
    assert_eq!(
        split.receiver_events,
        vec![(0.25, Origin::Status), (1.0, Origin::Status)]
    );
}

#[test]
fn audit_timeline_tl03_planar_chain() {
    let p = FightParams {
        damage: DamageVector::new().with(DamageType::Impact, 40.0),
        dot_modified_base: Some(400.0),
        multishot: 1.0,
        duration_seconds: 1.5,
        foe: frail_target(TargetMode::InfiniteHealth, 0.0, 0.0),
        target_at: Vec2::new(0.0, 4.0),
        others: vec![crate::formation::FoeSpec {
            id: "B".into(),
            params: frail_target(TargetMode::InstantRespawn, 0.0, 0.0),
            body_parts: mono_body(1.0),
            at: Vec2::new(2.0, 4.0),
        }],
        beam: Some(crate::model::BeamGeometry {
            ramp: None,
            range_m: 20.0,
            damage_radius_m: 0.0,
            radius_takes_multishot: false,
            chain_hops: 1,
            chain_range_m: 3.0,
            chain_damage_per_hop: 1.0,
            chain_compounds: false,
            chain_fanout: false,
            chain_takes_multishot: false,
            chain_nodes_have_radius: false,
            beams_count: 1,
            beams_acquire_deg: 0.0,
            beams_range_m: 0.0,
        }),
        ..bare(DamageType::Toxin)
    };
    let run = |fire_rate| {
        let p = FightParams {
            fire_rate,
            ..p.clone()
        };
        let mut rec = Record::window(0.0, 1.5, 10_000, 0);
        let r = run_once_traced(&p, &mut Rng::new(7), None, &mut rec);
        let hits: Vec<_> = rec
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                Kind::Damage(d) if e.subject == Some(1) => {
                    Some((e.t, d.origin, d.dtype, d.effective, d.killed))
                }
                _ => None,
            })
            .collect();
        println!(
            "fire_rate={fire_rate} shots={} kills={} B_hits={hits:?}",
            r.shots, r.kills
        );
        (r.shots, r.kills, hits)
    };
    let single = run(0.5);
    let double = run(0.8);
    assert_eq!((single.0, single.1), (1, 1));
    assert_eq!((double.0, double.1), (2, 1));
    assert!(single.2.iter().any(|&(t, o, ty, _, killed)| t == 1.0
        && o == Origin::Status
        && ty == DamageType::Toxin
        && killed));
    assert!(double
        .2
        .iter()
        .any(|&(t, o, _, _, killed)| t == 1.25 && o == Origin::Chain && killed));
    assert!(!double
        .2
        .iter()
        .any(|&(_, o, ty, _, _)| o == Origin::Status && ty == DamageType::Toxin));
}

#[test]
fn audit_timeline_tl04_magnetic_first_tick() {
    let wide = run_radial_receivers(RadialScenario::MagneticBreak, false);
    let split = run_radial_receivers(RadialScenario::MagneticBreak, true);
    assert_eq!((wide.kills, split.kills), (1, 1));
    assert!(wide.magnetic_break_damage > 0.0 && split.magnetic_break_damage > 0.0);
    assert!(wide.bystander_events.is_empty());
    assert_eq!(split.bystander_events, vec![(0.25, Origin::Status)]);
}

#[test]
fn audit_timeline_tl05_tl06_tail_chain() {
    let target = frail_target(TargetMode::InstantRespawn, 0.0, 0.0);
    let p = FightParams {
        damage: DamageVector::new().with(DamageType::Impact, 10.0),
        dot_modified_base: Some(400.0),
        fire_rate: 0.5,
        multishot: 1.0,
        duration_seconds: 1.5,
        foe: target.clone(),
        target_at: Vec2::new(0.0, 0.0),
        acid_shells: Some(crate::model::AcidShells {
            flat_damage: 450.0,
            health_fraction: 0.45,
            radius_m: 10.0,
        }),
        others: (1..=9)
            .map(|i| crate::formation::FoeSpec {
                id: format!("B{i}"),
                params: target.clone(),
                body_parts: mono_body(1.0),
                at: Vec2::new(f64::from(i) * 4.0, 0.0),
            })
            .collect(),
        ..bare(DamageType::Toxin)
    };
    let run = |to| {
        let mut rec = Record::window(0.0, to, 10_000, 0);
        let r = run_once_traced(&p, &mut Rng::new(7), None, &mut rec);
        let splashes: Vec<_> = rec
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                Kind::Damage(d) if d.origin == Origin::Splash => Some((e.t, e.subject)),
                _ => None,
            })
            .collect();
        assert!(rec.events().iter().any(|e| {
            e.t == 1.0
                && e.subject == Some(0)
                && matches!(&e.kind,
                Kind::Damage(d) if d.dtype == DamageType::Toxin && d.killed)
        }));
        println!(
            "to={to} shots={} kills={} taken={:?} splashes={splashes:?}",
            r.shots,
            r.kills,
            &r.taken.by_body().0[..10]
        );
        (r, splashes)
    };
    let (wide, in_wide) = run(2.0);
    let (narrow, in_narrow) = run(p.duration_seconds);
    assert_eq!(wide.shots, 1);

    // TL-05: the fight counts splashes but the record excludes them at to=end.
    assert!(!in_wide.is_empty() && in_wide.iter().all(|&(t, _)| t == p.duration_seconds));
    assert!(in_narrow.is_empty());
    assert_eq!(wide.tally.effective(), narrow.tally.effective());

    // TL-06: the eighth hand-off reaches B8 and the ninth never reaches B9.
    assert_eq!(wide.taken.by_body().0[8], 295.3125);
    assert_eq!(wide.taken.by_body().0[9], 0.0);
}

#[test]
fn audit_timeline_tl07a_tail_entities() {
    let make = |damage, at| {
        let mut field = cloud(crate::model::FieldStacking::Stack);
        field.damage = DamageVector::new().with(DamageType::Toxin, damage);
        field.modified_base = damage;
        field.duration_seconds = 1.0;
        field.first_tick_delay_seconds = at;
        field.takes_condition_overload = false;
        FightParams {
            damage: DamageVector::new().with(DamageType::Impact, 1.0),
            fire_rate: 0.5,
            multishot: 1.0,
            duration_seconds: 1.0,
            foe: frail_target(TargetMode::InstantRespawn, 0.0, 0.0),
            lingering: Some(field),
            ..flat_base()
        }
    };
    let p = make(45.0, 0.75).and_also(make(10.0, 0.25));
    let mut rec = Record::window(0.0, 1.0, 10_000, 0);
    let r = run_once_traced(&p, &mut Rng::new(7), None, &mut rec);
    let fields: Vec<_> = rec
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Damage(d) if d.origin == Origin::Field => {
                Some((e.t, d.combatant.0, d.effective, d.killed))
            }
            _ => None,
        })
        .collect();
    println!("shots={} kills={} fields={fields:?}", r.shots, r.kills);
    assert_eq!((r.shots, r.kills), (2, 1));
    assert_eq!(fields, vec![(0.75, 0, 45.0, false), (0.25, 1, 10.0, true)]);
}

#[test]
fn audit_timeline_tl07b_second_seat_dot() {
    let common = FightParams {
        damage: DamageVector::new().with(DamageType::Impact, 10.0),
        dot_modified_base: Some(100.0),
        fire_rate: 0.5,
        multishot: 1.0,
        duration_seconds: 1.5,
        foe: frail_target(TargetMode::InfiniteHealth, 0.0, 0.0),
        faction_multiplier: 1.0,
        ..flat_base()
    };
    let mut secondary = common.clone();
    secondary.forced_procs = vec![DamageType::Toxin];
    let run = |faction_multiplier| {
        let p = FightParams {
            faction_multiplier,
            ..common.clone()
        }
        .and_also(secondary.clone());
        let mut rec = Record::window(0.0, 1.5, 10_000, 0);
        let r = run_once_traced(&p, &mut Rng::new(7), None, &mut rec);
        let ticks: Vec<_> = rec
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                Kind::Damage(d) if d.origin == Origin::Status && d.dtype == DamageType::Toxin => {
                    Some((e.t, d.combatant.0, d.effective))
                }
                _ => None,
            })
            .collect();
        println!(
            "wielder_faction={faction_multiplier} shots={} ticks={ticks:?}",
            r.shots
        );
        assert_eq!(r.shots, 2);
        ticks
    };
    assert_eq!(run(1.0), vec![(1.0, 1, 50.5)]);
    assert_eq!(run(2.0), vec![(1.0, 1, 201.0)]);
}

#[test]
fn audit_timeline_tl08_corpse_deduplication() {
    let wide = run_radial_receivers(RadialScenario::AcidShells, false);
    let split = run_radial_receivers(RadialScenario::AcidShells, true);
    assert_eq!((wide.kills, split.kills), (2, 2));
    assert_eq!(wide.bystander_events, vec![(1.25, Origin::Splash)]);
    assert_eq!(
        split.bystander_events,
        vec![(0.5, Origin::Splash), (1.25, Origin::Splash)]
    );
}
