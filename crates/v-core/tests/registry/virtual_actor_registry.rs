use rstest::{fixture, rstest};

use v_core::actor::ActorParameters;

use v_core::actor::ActorRunnerParameters;
use v_core::registry::{RegistryBuilder, VirtualActorRegistry};

use crate::actors::test_actor::{TestActorFactory, TestVirtualActor};

#[fixture]
fn params() -> ActorRunnerParameters<TestActorFactory> {
    ActorRunnerParameters::<TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            lifetime: v_core::actor::Lifetime::Pinned,
            ..Default::default()
        },
        TestActorFactory,
    )
}

/// A registry built with the test actor registered on one executor.
#[fixture]
fn registry(params: ActorRunnerParameters<TestActorFactory>) -> VirtualActorRegistry {
    RegistryBuilder::default()
        .register_with_parameters("test_executor", params, None)
        .build()
}

#[rstest]
fn registry_should_contain_actor(registry: VirtualActorRegistry) {
    assert!(registry.contains::<TestVirtualActor>());
}
