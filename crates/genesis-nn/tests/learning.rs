//! The network learns, and learns the same way everywhere.

use genesis_nn::{Activation, Mlp, ONE, Spec, Target, Trace, mul, ratio};

fn seed(n: u8) -> [u8; 32] {
    [n; 32]
}

fn xor_spec() -> Spec {
    Spec {
        inputs: 2,
        hidden: vec![8],
        outputs: 1,
        hidden_activation: Activation::Relu,
        output_activation: Activation::Identity,
    }
}

const XOR: [([i32; 2], i32); 4] = [([0, 0], 0), ([0, ONE], ONE), ([ONE, 0], ONE), ([ONE, ONE], 0)];

fn train_xor(net: &mut Mlp, epochs: usize) {
    let mut t = Trace::default();
    for _ in 0..epochs {
        for (x, y) in XOR {
            net.train(&x, &[Target { output: 0, value: y }], ratio(1, 20), &mut t);
        }
    }
}

#[test]
fn arithmetic_rounds_to_nearest() {
    assert_eq!(mul(ONE, ONE), ONE);
    assert_eq!(mul(ONE / 2, ONE / 2), ONE / 4);
    assert_eq!(mul(-ONE, ONE / 2), -ONE / 2);
    assert_eq!(ratio(1, 3), 21845);
    assert_eq!(ratio(-1, 3), -21845);
    assert_eq!(ratio(1, 2), ONE / 2);
}

#[test]
fn same_seed_same_network_different_seed_different_network() {
    let a = Mlp::new(&xor_spec(), seed(1));
    let b = Mlp::new(&xor_spec(), seed(1));
    let c = Mlp::new(&xor_spec(), seed(2));
    assert_eq!(a.fingerprint(), b.fingerprint());
    assert_ne!(a.fingerprint(), c.fingerprint());
    assert_eq!(a.parameters(), 2 * 8 + 8 + 8 + 1);
}

#[test]
fn learning_is_bit_for_bit_repeatable() {
    let mut a = Mlp::new(&xor_spec(), seed(3));
    let mut b = Mlp::new(&xor_spec(), seed(3));
    train_xor(&mut a, 300);
    train_xor(&mut b, 300);
    assert_eq!(a, b);
    assert_eq!(a.steps(), 1200);
    // A saved network resumes exactly.
    let bytes = postcard::to_allocvec(&a).unwrap();
    let mut c: Mlp = postcard::from_bytes(&bytes).unwrap();
    train_xor(&mut a, 10);
    train_xor(&mut c, 10);
    assert_eq!(a.fingerprint(), c.fingerprint());
}

#[test]
fn learns_xor_on_most_seeds() {
    // XOR needs the hidden layer: a single layer cannot learn it.
    let mut learned = 0;
    for s in 1..=10 {
        let mut net = Mlp::new(&xor_spec(), seed(s));
        train_xor(&mut net, 2000);
        if XOR.iter().all(|(x, y)| (net.predict(x)[0] - y).abs() < ONE / 5) {
            learned += 1;
        }
    }
    assert!(learned >= 8, "learned XOR on only {learned} of 10 seeds");
}

/// A toy of what mind v1 lacks today: an agent that walks by night and by
/// day, and whose falls are more frequent in the dark, learns from its own
/// trips to expect more harm from a night trip, and the attribution names
/// the dark as the reason.
#[test]
fn learns_from_experience_that_dark_trips_hurt() {
    let spec = Spec {
        inputs: 2,
        hidden: vec![6],
        outputs: 1,
        hidden_activation: Activation::Relu,
        output_activation: Activation::HardSigmoid,
    };
    let mut net = Mlp::new(&spec, seed(7));
    let mut t = Trace::default();
    // Deterministic "experience": 1 trip in 4 in the dark ends in a fall,
    // 1 in 40 by day. Inputs: darkness (0 or 1) and trip length (0..1).
    let mut x: u32 = 12345;
    for trip in 0..4000u32 {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let dark = trip % 2 == 0;
        let length = ((x >> 8) % 1000) as i32 * ONE / 1000;
        let roll = (x >> 16) % 40;
        let fell = if dark { roll < 10 } else { roll < 1 };
        let harm = if fell { ONE } else { 0 };
        let input = [if dark { ONE } else { 0 }, length];
        net.train(&input, &[Target { output: 0, value: harm }], ratio(1, 100), &mut t);
    }
    let night = net.predict(&[ONE, ONE / 2])[0];
    let day = net.predict(&[0, ONE / 2])[0];
    assert!(night > day + ONE / 10, "night {night} vs day {day}");
    // Night harm should sit near 1/4, day harm near 1/40.
    assert!((night - ONE / 4).abs() < ONE / 10, "night {night}");
    assert!(day < ONE / 10, "day {day}");
    let why = net.attribution(&[ONE, ONE / 2], 0);
    assert!(why[0] > why[1].abs(), "the dark should be the main reason: {why:?}");
}

#[test]
fn only_targeted_outputs_learn() {
    let spec = Spec {
        inputs: 3,
        hidden: vec![],
        outputs: 2,
        hidden_activation: Activation::Relu,
        output_activation: Activation::Identity,
    };
    let mut net = Mlp::new(&spec, seed(9));
    let before = net.predict(&[ONE, 0, ONE])[1];
    let mut t = Trace::default();
    for _ in 0..100 {
        net.train(&[ONE, 0, ONE], &[Target { output: 0, value: 3 * ONE }], ratio(1, 10), &mut t);
    }
    assert!((net.predict(&[ONE, 0, ONE])[0] - 3 * ONE).abs() < ONE / 50);
    assert_eq!(net.predict(&[ONE, 0, ONE])[1], before);
}

#[test]
fn extreme_inputs_and_targets_do_not_overflow() {
    let spec = Spec {
        inputs: 64,
        hidden: vec![64, 64],
        outputs: 4,
        hidden_activation: Activation::HardTanh,
        output_activation: Activation::Identity,
    };
    let mut net = Mlp::new(&spec, seed(11));
    let mut t = Trace::default();
    let x = [i32::MAX; 64];
    for _ in 0..50 {
        net.train(&x, &[Target { output: 3, value: i32::MIN }], ONE, &mut t);
    }
    assert_eq!(net.predict(&x).len(), 4);
}

#[test]
fn update_is_train_with_one_target() {
    let spec = xor_spec();
    let mut a = Mlp::new(&spec, seed(5));
    let mut b = a.clone();
    let mut t = Trace::default();
    for (x, y) in XOR {
        a.update(&x, 0, y, 4, &mut t);
        b.train(&x, &[Target { output: 0, value: y }], ONE >> 4, &mut t);
    }
    assert_eq!(a, b);
}
