//! Speed of one decision and one learning step of a mind-sized network.
//! `cargo run --release -p genesis-nn --example bench`

use genesis_nn::{Activation, Mlp, ONE, Spec, Target, Trace, ratio};
use std::time::Instant;

fn main() {
    for (inputs, hidden, outputs) in [(30u16, 16u16, 10u16), (16, 32, 8), (32, 64, 16), (64, 128, 16)] {
        let spec = Spec {
            inputs,
            hidden: vec![hidden],
            outputs,
            hidden_activation: Activation::Relu,
            output_activation: Activation::Identity,
        };
        let mut net = Mlp::new(&spec, [1; 32]);
        let mut t = Trace::default();
        let x: Vec<i32> = (0..i32::from(inputs)).map(|i| (i * 977) % ONE).collect();
        let n = 200_000u32;
        let start = Instant::now();
        let mut sink = 0i64;
        for _ in 0..n {
            sink += i64::from(net.forward(&x, &mut t)[0]);
        }
        let fwd = start.elapsed().as_nanos() / u128::from(n);
        let start = Instant::now();
        for i in 0..n {
            sink +=
                net.train(&x, &[Target { output: (i % u32::from(outputs)) as u16, value: ONE }], ratio(1, 100), &mut t);
        }
        let train = start.elapsed().as_nanos() / u128::from(n);
        println!(
            "{inputs}-{hidden}-{outputs} ({} parameters): forward {fwd} ns, train step {train} ns  [{sink}]",
            net.parameters()
        );
    }
}
