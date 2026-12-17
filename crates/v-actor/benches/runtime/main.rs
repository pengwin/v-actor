//! Benchmarks of actor activation and message throughput. Run with `just bench`.
// The nightly of `just lint-arch` needs more query depth for the async send path, as v-runtime does.
#![recursion_limit = "256"]

mod actors;
mod harness;
mod scenarios;

fn main() {
    scenarios::run();
}
