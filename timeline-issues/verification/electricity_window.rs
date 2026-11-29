use super::*;

type ElectricWindowOutcome = (u32, Vec<f64>);

fn electricity_window_outcomes() -> (ElectricWindowOutcome, ElectricWindowOutcome) {
    use crate::fight::debuffs::DebuffState;
    use crate::fight::procs::{drain_area_procs, settle_procs, DEPTH_PROC};
    use crate::fight::scale::InstanceScale;
    use crate::fight::target_state::{Body, TargetState};
    use crate::fight::ticks::settle_crowd_ticks;
    use crate::rules::space::{Neighbours, Vec2};

    let make_foe = |id: &str, x: f64, hp: f64, mode: TargetMode| crate::formation::FoeSpec {
        id: id.into(),
        params: Foe {
            base_health: hp,
            mode,
            ..Foe::training_dummy()
        },
        body_parts: mono_body(1.0),
        at: Vec2::new(x, 0.0),
    };
    let p = FightParams {
        damage: DamageVector::new().with(DamageType::Electricity, 100.0),
        foe: Foe::training_dummy(),
        target_at: Vec2::new(-100.0, 0.0), // idle body 0
        others: vec![
            make_foe("A", 0.0, 1e9, TargetMode::InfiniteHealth),
            make_foe("B", 2.0, 100_000.0, TargetMode::InstantRespawn),
            make_foe("C", 4.0, 1e9, TargetMode::InfiniteHealth),
        ],
        body_parts: mono_body(1.0),
        status_duration_multiplier: 1.0,
        ..flat_base()
    };
    let near = Neighbours::build(&p.body_positions());
    let run = |horizons: &[f64]| {
        let mut bodies = vec![Body {
            irradiate: Default::default(),
            state: TargetState::spawn(&p.foe, p.target_at),
            debuffs: DebuffState::default(),
            fallen: false,
        }];
        for o in &p.others {
            bodies.push(Body {
                irradiate: Default::default(),
                state: TargetState::spawn(&o.params, o.at),
                debuffs: DebuffState::default(),
                fallen: false,
            });
        }
        let mut w = windows_for(&p);
        let mut gal = GalStacks::default();
        let mut arc = ArcRuntime::init(&p);
        let mut r = RunResult::default();
        let mut rec = crate::record::Record::off();
        let mut rng_s = Rng::new(7);
        let mut rng_a = Rng::new(8);

        // Establish real proc clocks, including their valid initial ticks.
        // A's later tick at 1.25 kills weakened B; B's 1.75 tick must cancel.
        for (host, at, mb, until) in [(1usize, 0.25, 4_000.0, 0.5), (2usize, 0.75, 10.0, 1.0)] {
            let fp = p.body(host).unwrap().params;
            let bh = &mut bodies[host];
            let mit = bh.debuffs.mitigation(at, 1.0, 0.0, 1.0);
            settle_procs(
                &[DamageType::Electricity],
                Seat::WIELDER,
                at,
                host,
                InstanceScale {
                    native_source: None,
                    native_part: None,
                    mb_live: mb,
                    crit_multiplier: 1.0,
                    part_factor: 1.0,
                    landing: ProcLanding::default(),
                    attrition: 1.0,
                    xh_bracket: 1.0,
                    status_damage_live: 0.0,
                },
                &mut bh.debuffs,
                &mut gal,
                &mut arc,
                &mut bh.state,
                &p,
                &p,
                &mit,
                &mut r,
                &mut rec,
                &mut rng_s,
                fp,
                DEPTH_PROC,
            );
            settle_crowd_ticks(
                &mut w,
                &mut bodies,
                &mut gal,
                &mut arc,
                until,
                &p,
                &p,
                &mut r,
                &mut rec,
                &mut rng_s,
            );
            drain_area_procs(
                &mut w,
                &mut bodies,
                &p,
                &p,
                &near,
                &mut gal,
                &mut arc,
                &mut r,
                &mut rec,
                until,
                &mut rng_a,
                &mut rng_s,
            );
        }
        assert_eq!(r.kills, 0, "fixture must not kill B during setup");
        assert!(bodies[2].state.health > 100.0);
        assert!(bodies[1]
            .debuffs
            .dots
            .iter()
            .any(|d| d.dtype == DamageType::Electricity && (d.next_tick - 1.25).abs() < 1e-9));
        assert!(bodies[2]
            .debuffs
            .dots
            .iter()
            .any(|d| d.dtype == DamageType::Electricity && (d.next_tick - 1.75).abs() < 1e-9));
        bodies[2].state.health = 100.0;
        let before_gen = bodies[2].state.generation;
        let mut r = RunResult::default();
        let mut rec = crate::record::Record::window(1.0, 2.0, 1000, 0);

        for &until in horizons {
            settle_crowd_ticks(
                &mut w,
                &mut bodies,
                &mut gal,
                &mut arc,
                until,
                &p,
                &p,
                &mut r,
                &mut rec,
                &mut rng_s,
            );
            drain_area_procs(
                &mut w,
                &mut bodies,
                &p,
                &p,
                &near,
                &mut gal,
                &mut arc,
                &mut r,
                &mut rec,
                until,
                &mut rng_a,
                &mut rng_s,
            );
        }
        assert_eq!(bodies[2].state.generation, before_gen + 1);
        let c_times: Vec<f64> = rec
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                crate::record::Kind::Damage(d)
                    if e.subject == Some(3)
                        && d.origin == crate::record::Origin::Status
                        && d.dtype == DamageType::Electricity =>
                {
                    Some(e.t)
                }
                _ => None,
            })
            .collect();
        (r.kills, c_times)
    };
    let split = run(&[1.5, 2.0]);
    let wide = run(&[2.0]);
    (wide, split)
}

// Run the same input as the regression test below while asserting the audited
// revision's observed behavior.
#[test]
fn audit_timeline_tl01_electricity_window() {
    let (wide, split) = electricity_window_outcomes();
    println!("wide={wide:?}, split={split:?}");
    assert_eq!(wide, (1, vec![1.75]));
    assert_eq!(split, (1, Vec::new()));
}

#[test]
fn earlier_radial_kill_cancels_later_electric_tick_independent_of_window() {
    let (wide, split) = electricity_window_outcomes();
    assert_eq!(split, (1, Vec::new()));
    assert_eq!(wide, split, "event order must not depend on drain window");
}
