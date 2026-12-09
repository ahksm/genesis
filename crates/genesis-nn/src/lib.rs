//! Small learned networks for the minds of Genesis agents.
//!
//! The world, the body and the senses of Genesis are computed by laws with
//! sources. What an agent makes of its sensations (that the dark is
//! dangerous, that a place has food, that a person is kind) should not be a
//! hand-written rule: the agent should learn it from its own experience.
//! This crate gives a mind the tool for that: a small multilayer perceptron
//! that learns online, one experience at a time.
//!
//! Every number is an integer in fixed point ([`Fx`], 16 fractional bits),
//! so a network gives the same outputs and learns the same weights on any
//! computer, and a world with learning agents still replays bit for bit.
//! There is no floating point, no hash map, no clock and no I/O here; the
//! test `tests/purity.rs` checks it.
//!
//! A network starts from weights drawn from a seed (the mind keys the seed
//! by world seed and agent, so no two agents start alike) and knows
//! nothing. It learns only from targets its owner gives it (for example the
//! harm that followed a trip), so mode C holds: no knowledge enters from
//! outside the agent's life.
//!
//! [`Mlp::attribution`] says how much each input pushed an output, so a
//! learned judgement can be explained in the cause record ("the trip was
//! valued low mostly because of the dark").

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

/// Fixed-point number: a raw `i32` with [`FRAC`] fractional bits.
pub type Fx = i32;

/// Fractional bits of [`Fx`].
pub const FRAC: u32 = 16;
/// 1.0 in [`Fx`].
pub const ONE: Fx = 1 << FRAC;
/// Largest magnitude of an input, an activation or a weight (64.0).
/// Keeping values below this keeps every sum of products far from
/// overflowing an `i64`, so no result depends on wrap-around.
pub const LIMIT: Fx = 64 * ONE;
/// Largest magnitude of one error signal passed back through a layer (8.0).
pub const CLIP: Fx = 8 * ONE;

/// `num / den` as [`Fx`], rounded to nearest (ties up). `den` must not be 0.
pub const fn ratio(num: i64, den: i64) -> Fx {
    let q = (num << FRAC) * 2 / den;
    sat(if q >= 0 { (q + 1) / 2 } else { -((1 - q) / 2) })
}

/// Clamps an `i64` into the [`Fx`] range [-LIMIT, LIMIT].
const fn sat(v: i64) -> Fx {
    if v > LIMIT as i64 {
        LIMIT
    } else if v < -(LIMIT as i64) {
        -LIMIT
    } else {
        v as i32
    }
}

/// Rounds a product with 2·FRAC fractional bits back to [`Fx`]: to
/// nearest, ties toward +∞ (arithmetic shift is a floor on every target).
const fn round_shift(v: i64) -> i64 {
    (v + (1 << (FRAC - 1))) >> FRAC
}

/// `a · b` in fixed point, rounded and clamped.
pub const fn mul(a: Fx, b: Fx) -> Fx {
    sat(round_shift(a as i64 * b as i64))
}

/// Non-linearity of a layer. All are piecewise linear, so they are exact
/// in integers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activation {
    /// `max(0, z)`.
    Relu,
    /// `z` clamped to [-1, 1].
    HardTanh,
    /// `z` clamped to [0, 1]: a probability-like output.
    HardSigmoid,
    /// `z` unchanged (the output of a regression).
    Identity,
}

impl Activation {
    fn apply(self, z: Fx) -> Fx {
        match self {
            Self::Relu => z.max(0),
            Self::HardTanh => z.clamp(-ONE, ONE),
            Self::HardSigmoid => z.clamp(0, ONE),
            Self::Identity => z,
        }
    }

    /// Whether the slope at `z` is 1 (it is 0 elsewhere).
    fn passes(self, z: Fx) -> bool {
        match self {
            Self::Relu => z > 0,
            Self::HardTanh => z > -ONE && z < ONE,
            Self::HardSigmoid => z > 0 && z < ONE,
            Self::Identity => true,
        }
    }

    /// Whether an output unit passes the error `err` (output − target)
    /// back. Besides the slope-1 region, a clamped output passes an error
    /// that would move it back into its range; otherwise a saturated
    /// output could never learn again.
    fn passes_back(self, z: Fx, err: i64) -> bool {
        let (low, high) = match self {
            Self::Relu => (0, Fx::MAX),
            Self::HardTanh => (-ONE, ONE),
            Self::HardSigmoid => (0, ONE),
            Self::Identity => return true,
        };
        self.passes(z) || (z >= high && err > 0) || (z <= low && err < 0)
    }
}

/// Shape of a network.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spec {
    pub inputs: u16,
    /// Sizes of the hidden layers, input side first. May be empty.
    pub hidden: Vec<u16>,
    pub outputs: u16,
    pub hidden_activation: Activation,
    pub output_activation: Activation,
}

/// One fully connected layer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Layer {
    inputs: u16,
    outputs: u16,
    activation: Activation,
    /// Row-major: `weights[o * inputs + i]`.
    weights: Vec<Fx>,
    biases: Vec<Fx>,
}

/// A multilayer perceptron in fixed point.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mlp {
    layers: Vec<Layer>,
    /// Number of training steps taken.
    steps: u64,
}

/// Working memory of a forward pass, reused between calls so that a mind
/// does not allocate on every decision.
#[derive(Clone, Debug, Default)]
pub struct Trace {
    /// `acts[0]` is the (clamped) input; `acts[l + 1]` the output of layer l.
    acts: Vec<Vec<Fx>>,
    /// Pre-activation of layer l.
    pre: Vec<Vec<Fx>>,
    /// Error signal of the current layer and of the one below.
    delta: Vec<Fx>,
    delta_below: Vec<Fx>,
}

/// One target of a training step: output index and the wanted value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub output: u16,
    pub value: Fx,
}

impl Mlp {
    /// A network of shape `spec` with weights drawn from `seed`: uniform in
    /// ±sqrt(6 / fan-in) (He et al. 2015), biases zero. The same spec and
    /// seed give the same network everywhere.
    pub fn new(spec: &Spec, seed: [u8; 32]) -> Self {
        assert!(spec.inputs > 0 && spec.outputs > 0, "a network needs inputs and outputs");
        let mut sizes = vec![spec.inputs];
        sizes.extend(spec.hidden.iter().copied());
        sizes.push(spec.outputs);
        let last = sizes.len() - 2;
        let layers = (0..sizes.len() - 1)
            .map(|l| {
                let (inputs, outputs) = (sizes[l], sizes[l + 1]);
                assert!(outputs > 0, "a layer needs at least one unit");
                let mut rng = layer_rng(seed, l as u32);
                let fan_in = u64::from(inputs);
                let scale = ((6u64 << (2 * FRAC)) / fan_in).isqrt() as u32;
                let weights = (0..usize::from(inputs) * usize::from(outputs))
                    .map(|_| below(&mut rng, 2 * scale + 1) as i32 - scale as i32)
                    .collect();
                Layer {
                    inputs,
                    outputs,
                    activation: if l == last { spec.output_activation } else { spec.hidden_activation },
                    weights,
                    biases: vec![0; usize::from(outputs)],
                }
            })
            .collect();
        Self { layers, steps: 0 }
    }

    pub fn inputs(&self) -> usize {
        usize::from(self.layers[0].inputs)
    }

    pub fn outputs(&self) -> usize {
        usize::from(self.layers[self.layers.len() - 1].outputs)
    }

    /// Training steps taken so far.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Number of weights and biases.
    pub fn parameters(&self) -> usize {
        self.layers.iter().map(|l| l.weights.len() + l.biases.len()).sum()
    }

    /// Runs the network on `x` and returns the outputs (kept in `trace`).
    /// Inputs are clamped to ±[`LIMIT`].
    pub fn forward<'t>(&self, x: &[Fx], trace: &'t mut Trace) -> &'t [Fx] {
        assert_eq!(x.len(), self.inputs(), "wrong number of inputs");
        let n = self.layers.len();
        trace.acts.resize_with(n + 1, Vec::new);
        trace.pre.resize_with(n, Vec::new);
        trace.acts[0].clear();
        trace.acts[0].extend(x.iter().map(|&v| v.clamp(-LIMIT, LIMIT)));
        for (l, layer) in self.layers.iter().enumerate() {
            let (below, above) = trace.acts.split_at_mut(l + 1);
            let input = &below[l];
            let out = &mut above[0];
            let pre = &mut trace.pre[l];
            out.clear();
            pre.clear();
            let k = usize::from(layer.inputs);
            for o in 0..usize::from(layer.outputs) {
                let row = &layer.weights[o * k..(o + 1) * k];
                let mut acc: i64 = i64::from(layer.biases[o]) << FRAC;
                for (w, a) in row.iter().zip(input) {
                    acc += i64::from(*w) * i64::from(*a);
                }
                let z = sat(round_shift(acc));
                pre.push(z);
                out.push(layer.activation.apply(z));
            }
        }
        &trace.acts[n]
    }

    /// Outputs for `x` (allocating; for tests and tools).
    pub fn predict(&self, x: &[Fx]) -> Vec<Fx> {
        let mut t = Trace::default();
        self.forward(x, &mut t).to_vec()
    }

    /// One step of stochastic gradient descent on the squared error of the
    /// given targets (other outputs are left alone): this is how a mind
    /// learns from one experience, for example a temporal-difference target
    /// (Sutton & Barto 2018, ch. 9). `rate` is the learning rate in [`Fx`].
    /// Returns the squared error before the step, in [`Fx`].
    pub fn train(&mut self, x: &[Fx], targets: &[Target], rate: Fx, trace: &mut Trace) -> i64 {
        self.forward(x, trace);
        let n = self.layers.len();
        let out_layer = &self.layers[n - 1];
        trace.delta.clear();
        trace.delta.resize(usize::from(out_layer.outputs), 0);
        let mut loss: i64 = 0;
        for t in targets {
            let o = usize::from(t.output);
            assert!(o < trace.delta.len(), "target output out of range");
            let err = i64::from(trace.acts[n][o]) - i64::from(t.value.clamp(-LIMIT, LIMIT));
            loss += round_shift(err * err);
            let passes = out_layer.activation.passes_back(trace.pre[n - 1][o], err);
            trace.delta[o] = if passes { err.clamp(-i64::from(CLIP), i64::from(CLIP)) as Fx } else { 0 };
        }
        for l in (0..n).rev() {
            let layer = &mut self.layers[l];
            let k = usize::from(layer.inputs);
            let input = &trace.acts[l];
            // The error passed down uses the weights before this step.
            if l > 0 {
                trace.delta_below.clear();
                trace.delta_below.resize(k, 0);
                for i in 0..k {
                    let mut acc: i64 = 0;
                    for o in 0..usize::from(layer.outputs) {
                        acc += i64::from(layer.weights[o * k + i]) * i64::from(trace.delta[o]);
                    }
                    trace.delta_below[i] = round_shift(acc).clamp(-i64::from(CLIP), i64::from(CLIP)) as Fx;
                }
            }
            for o in 0..usize::from(layer.outputs) {
                let d = trace.delta[o];
                if d == 0 {
                    continue;
                }
                let step = mul(rate, d);
                for (w, a) in layer.weights[o * k..(o + 1) * k].iter_mut().zip(input) {
                    *w = (*w - mul(rate, mul(d, *a))).clamp(-LIMIT, LIMIT);
                }
                layer.biases[o] = (layer.biases[o] - step).clamp(-LIMIT, LIMIT);
            }
            if l > 0 {
                let act = self.layers[l - 1].activation;
                for i in 0..k {
                    if !act.passes(trace.pre[l - 1][i]) {
                        trace.delta_below[i] = 0;
                    }
                }
                std::mem::swap(&mut trace.delta, &mut trace.delta_below);
            }
        }
        self.steps += 1;
        loss
    }

    /// One temporal-difference style update of a single output: moves
    /// output `output` toward `target` with learning rate 2^-`rate_shift`.
    /// A shorthand for [`Mlp::train`] with one target, for minds that keep
    /// one value per option. Returns the squared error before the step.
    pub fn update(&mut self, x: &[Fx], output: u16, target: Fx, rate_shift: u8, trace: &mut Trace) -> i64 {
        let rate = ONE >> u32::from(rate_shift).min(FRAC);
        self.train(x, &[Target { output, value: target }], rate, trace)
    }

    /// How much each input pushed output `output` at `x`: gradient × input
    /// (Shrikumar et al. 2016; Ancona et al. 2018). For a network without
    /// hidden layers the terms sum to the output minus its bias. Used to
    /// explain a learned judgement in the cause record.
    pub fn attribution(&self, x: &[Fx], output: usize) -> Vec<Fx> {
        let mut t = Trace::default();
        self.forward(x, &mut t);
        let n = self.layers.len();
        assert!(output < self.outputs(), "output out of range");
        let mut delta = vec![0; self.outputs()];
        delta[output] = if self.layers[n - 1].activation.passes(t.pre[n - 1][output]) { ONE } else { 0 };
        for l in (0..n).rev() {
            let layer = &self.layers[l];
            let k = usize::from(layer.inputs);
            let mut below = vec![0; k];
            for (i, b) in below.iter_mut().enumerate() {
                let mut acc: i64 = 0;
                for (o, d) in delta.iter().enumerate() {
                    acc += i64::from(layer.weights[o * k + i]) * i64::from(*d);
                }
                *b = sat(round_shift(acc));
                if l > 0 && !self.layers[l - 1].activation.passes(t.pre[l - 1][i]) {
                    *b = 0;
                }
            }
            delta = below;
        }
        delta.iter().zip(&t.acts[0]).map(|(g, a)| mul(*g, *a)).collect()
    }

    /// BLAKE3 of the shape, the weights and the step count: two networks
    /// with the same fingerprint compute the same function.
    pub fn fingerprint(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new_derive_key("genesis.nn.mlp.v1");
        h.update(&self.steps.to_le_bytes());
        for layer in &self.layers {
            h.update(&layer.inputs.to_le_bytes());
            h.update(&layer.outputs.to_le_bytes());
            h.update(&[layer.activation as u8]);
            for w in layer.weights.iter().chain(&layer.biases) {
                h.update(&w.to_le_bytes());
            }
        }
        h.finalize().into()
    }
}

/// The weight stream of layer `l`.
fn layer_rng(seed: [u8; 32], l: u32) -> ChaCha8Rng {
    let mut h = blake3::Hasher::new_derive_key("genesis.nn.init.v1");
    h.update(&seed);
    h.update(&l.to_le_bytes());
    ChaCha8Rng::from_seed(h.finalize().into())
}

/// Uniform integer in `0..n` without modulo bias (Lemire's method).
fn below(rng: &mut ChaCha8Rng, n: u32) -> u32 {
    if n == 0 {
        return 0;
    }
    let threshold = n.wrapping_neg() % n;
    loop {
        let m = u64::from(rng.next_u32()) * u64::from(n);
        if (m as u32) >= threshold {
            return (m >> 32) as u32;
        }
    }
}
