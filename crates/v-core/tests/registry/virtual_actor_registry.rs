use v_core::actor::ActorParameters;
use v_tokio_runtime::TokioRuntime;

use v_core::actor::ActorRunnerParameters;

use v_core::registry::RegistryBuilder;

use crate::actors::test_actor::{TestActor, TestActorFactory, TestVirtualActor};

#[tokio::test]
async fn registry_should_contain_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let params = ActorRunnerParameters::<TokioRuntime, TestActor> {
        parameters: ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        factory: TestActorFactory,
    };

    // act
    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params, None)
        .build();

    // assert
    assert!(registry.contains::<TestVirtualActor>());

    Ok(())
}
