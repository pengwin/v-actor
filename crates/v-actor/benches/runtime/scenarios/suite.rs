use criterion::Criterion;

use crate::harness::Caller;

use super::{activation, baseline, directory, remote, throughput};

/// Runs every group; command line arguments filter them as usual for criterion.
pub fn run() {
    let caller = Caller::new();
    let mut criterion = Criterion::default().configure_from_args();
    activation::one_by_one(&mut criterion, &caller);
    activation::concurrent(&mut criterion, &caller);
    activation::first_of_type(&mut criterion, &caller);
    activation::populated(&mut criterion, &caller);
    throughput::ask(&mut criterion, &caller);
    throughput::tell(&mut criterion, &caller);
    directory::concurrent_starts(&mut criterion, &caller);
    directory::ask(&mut criterion, &caller);
    directory::tell(&mut criterion, &caller);
    directory::actor_ask(&mut criterion, &caller);
    directory::migration(&mut criterion, &caller);
    remote::ask_latency(&mut criterion, &caller);
    remote::ask_throughput(&mut criterion, &caller);
    remote::directory_latency(&mut criterion, &caller);
    baseline::activation(&mut criterion, &caller);
    baseline::throughput(&mut criterion, &caller);
    criterion.final_summary();
}
