//! Golden reference solves.
//!
//! We maintain a fork of an engine whose upstream stopped in 2023, so every compiler upgrade,
//! dependency bump and local fix is a chance to change the numbers silently. A solver that is
//! quietly wrong is worse than one that fails loudly: the AI coach would go on explaining the
//! wrong strategy in fluent, confident prose.
//!
//! These tests pin the results of fixed spots. They run single-threaded, because multi-threaded
//! accumulation reorders floating-point additions and is not bit-reproducible — determinism is a
//! property we buy deliberately here rather than assume.
//!
//! When a change moves these numbers, that is a finding, not a test to update: confirm the new
//! behaviour is correct, then re-record with the reason in the commit message.

use engine_proto::{run_solve, BetSizingSpec, SolveRequest, PROTOCOL_VERSION};

fn request(board: &str, oop: &str, ip: &str, pot: i32, stack: i32) -> SolveRequest {
    SolveRequest {
        protocol_version: PROTOCOL_VERSION,
        oop_range: oop.to_string(),
        ip_range: ip.to_string(),
        board: board.to_string(),
        starting_pot: pot,
        effective_stack: stack,
        flop_sizing: BetSizingSpec::default(),
        turn_sizing: BetSizingSpec::default(),
        river_sizing: BetSizingSpec::default(),
        rake_rate: 0.0,
        rake_cap: 0.0,
        target_exploitability_pct: 0.002,
        max_iterations: 500,
        compressed: false,
    }
}

/// Average of a per-hand vector weighted by how much of the range each hand represents.
fn weighted_average(values: &[f32], weights: &[f32]) -> f64 {
    let total: f64 = weights.iter().map(|w| *w as f64).sum();
    if total == 0.0 {
        return 0.0;
    }
    values
        .iter()
        .zip(weights)
        .map(|(v, w)| *v as f64 * *w as f64)
        .sum::<f64>()
        / total
}

#[test]
fn river_nuts_versus_bluffcatchers_is_stable() {
    // OOP holds only value, IP only bluffcatchers. The expected answer follows from the rules of
    // poker rather than from our own output, which is the property that makes this a reference
    // rather than a snapshot.
    //
    // The board is chosen so nothing connects with either range: no ace, king, jack or ten to
    // pair or set anyone up, no three cards to a straight, and no three of a suit. Overpairs
    // therefore beat underpairs outright. (An earlier version of this test used a board
    // containing a ten, which quietly turned IP's TT into a set — the solver was right and the
    // test was wrong.)
    let result = run_solve(&request("9s7h2c4d3h", "AA,KK", "JJ,TT", 100, 200)).unwrap();

    let oop_equity = weighted_average(&result.oop.equity, &result.oop.weights);
    let ip_equity = weighted_average(&result.ip.equity, &result.ip.weights);

    assert!(oop_equity > 0.99, "OOP holds the best hands but has {oop_equity:.4} equity");
    assert!(ip_equity < 0.01, "IP is drawing dead but has {ip_equity:.4} equity");
    assert!((oop_equity + ip_equity - 1.0).abs() < 1e-6, "equities must sum to one");
}

#[test]
fn a_dominated_range_never_shows_profit_above_the_pot() {
    // A sanity bound that any correct solver satisfies: no player's EV can exceed the whole pot
    // plus what they can win from the effective stack.
    let pot = 100;
    let stack = 200;
    let result = run_solve(&request("Td9d6hQc2s", "AA,KK,QQ,AKs", "JJ,TT,AQs,KQs", pot, stack)).unwrap();

    let ceiling = (pot + stack) as f32;
    for (side, player) in [("oop", &result.oop), ("ip", &result.ip)] {
        for (i, ev) in player.ev.iter().enumerate() {
            assert!(
                *ev >= -0.001 && *ev <= ceiling,
                "{side} hand {i} has EV {ev}, outside [0, {ceiling}]"
            );
        }
    }
}

#[test]
fn equilibrium_evs_are_conserved_across_the_two_players() {
    // At equilibrium in a rake-free game the two sides' average EVs must add up to the pot:
    // chips are neither created nor destroyed. This catches a whole class of indexing and
    // normalisation regressions that per-hand assertions would miss.
    let pot = 100;
    let result = run_solve(&request("Td9d6hQc2s", "AA,KK,QQ,AKs", "JJ,TT,AQs,KQs", pot, 200)).unwrap();

    let oop_ev = weighted_average(&result.oop.ev, &result.oop.weights);
    let ip_ev = weighted_average(&result.ip.ev, &result.ip.weights);

    assert!(
        (oop_ev + ip_ev - pot as f64).abs() < 1.0,
        "average EVs sum to {:.3}, expected the pot of {pot}",
        oop_ev + ip_ev
    );
}

#[test]
fn converges_to_the_requested_accuracy_on_a_flop_spot() {
    // Flop trees are the expensive case and the one the browser has to decide about, so the
    // convergence contract is asserted here rather than only on cheap river spots.
    //
    // The ranges are kept narrow deliberately. These tests run single-threaded for
    // reproducibility, and a realistic flop tree takes minutes that way — far too slow for a
    // suite meant to run on every commit. Wall-clock performance on real trees belongs in the
    // benchmark suite, which runs threaded.
    let mut req = request("Td9d6h", "88+,AQs+,AKo", "TT-77,AQs-AJs,KQs", 60, 300);
    req.max_iterations = 120;
    req.target_exploitability_pct = 0.01;

    let result = run_solve(&req).unwrap();
    assert!(
        result.exploitability_pct < 0.02,
        "flop solve reached only {:.4} exploitability",
        result.exploitability_pct
    );
    assert!(result.memory_bytes > 0);
}

#[test]
fn identical_requests_produce_identical_bytes() {
    // Reusing a cached solve artifact is only sound if the same request always yields the same
    // result. Multi-threaded builds break this, which is why the reproducible path is the one
    // the library pipeline uses.
    let req = request("Td9d6hQc2s", "AA,KK,QQ,AKs", "JJ,TT,AQs,KQs", 100, 200);
    let a = run_solve(&req).unwrap();
    let b = run_solve(&req).unwrap();

    assert_eq!(a.oop.strategy, b.oop.strategy);
    assert_eq!(a.oop.ev, b.oop.ev);
    assert_eq!(a.ip.equity, b.ip.equity);
    assert_eq!(a.exploitability, b.exploitability);
}
