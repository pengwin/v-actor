use v_actor::{
    message::FromMessage,
    prelude::{
        Actor, ActorContext, ActorName, MessageContext, MessageHandler, RuntimeRef, VirtualActor,
        actor_name_literal,
    },
    runtime::ActorRegistryBuilder,
    transport::ZeroServerTransport,
};

use crate::harness::BenchResult;

use super::{Gc, Touch, Worker, WorkerFactory};

/// Number of actor types a benchmark may spread its actors over.
pub const TYPE_COUNT: usize = 64;

/// Index of the type kept out of the measurements; touching it starts the executors.
pub const WARM_UP_TYPE: usize = TYPE_COUNT;

/// The type used where a benchmark needs only one.
pub type Single = Type00;

/// Declares the virtual actor types and the functions that pick one by its index.
macro_rules! actor_types {
    ($($index:literal => $name:ident,)+) => {
        $(
            #[derive(VirtualActor)]
            #[message(Touch)]
            #[id(u64)]
            pub struct $name;

            impl Actor for Worker<$name> {
                type VirtualActor = $name;

                fn name() -> ActorName {
                    static NAME: ActorName = actor_name_literal!("Worker");
                    NAME.clone()
                }
            }

            impl MessageHandler<Touch> for Worker<$name> {
                async fn handle(
                    &mut self,
                    _: MessageContext<Touch>,
                    _: &ActorContext<$name>,
                ) -> u64 {
                    self.touch()
                }
            }
        )+

        /// Registers every type on the executor of `builder`.
        pub fn register_all(
            builder: ActorRegistryBuilder<ZeroServerTransport>,
            gc: Gc,
        ) -> ActorRegistryBuilder<ZeroServerTransport> {
            builder$(.register(WorkerFactory::<$name>::new(gc)))+
        }

        /// Sends one message to actor `id` of the type with the given index and waits for the
        /// reply. The first message of an id activates it.
        pub async fn touch(runtime: &RuntimeRef, type_index: usize, id: u64) -> BenchResult<u64> {
            match type_index {
                $($index => touch_as::<$name>(runtime, id).await,)+
                _ => Err(format!("no actor type {type_index}").into()),
            }
        }
    };
}

async fn touch_as<V>(runtime: &RuntimeRef, id: u64) -> BenchResult<u64>
where
    V: VirtualActor<Id = u64, Envelope: FromMessage<Touch>>,
{
    let address = runtime.local_addr::<V>(&id)?;
    Ok(address.send_local(Touch.into()).await?)
}

actor_types! {
    0 => Type00,
    1 => Type01,
    2 => Type02,
    3 => Type03,
    4 => Type04,
    5 => Type05,
    6 => Type06,
    7 => Type07,
    8 => Type08,
    9 => Type09,
    10 => Type10,
    11 => Type11,
    12 => Type12,
    13 => Type13,
    14 => Type14,
    15 => Type15,
    16 => Type16,
    17 => Type17,
    18 => Type18,
    19 => Type19,
    20 => Type20,
    21 => Type21,
    22 => Type22,
    23 => Type23,
    24 => Type24,
    25 => Type25,
    26 => Type26,
    27 => Type27,
    28 => Type28,
    29 => Type29,
    30 => Type30,
    31 => Type31,
    32 => Type32,
    33 => Type33,
    34 => Type34,
    35 => Type35,
    36 => Type36,
    37 => Type37,
    38 => Type38,
    39 => Type39,
    40 => Type40,
    41 => Type41,
    42 => Type42,
    43 => Type43,
    44 => Type44,
    45 => Type45,
    46 => Type46,
    47 => Type47,
    48 => Type48,
    49 => Type49,
    50 => Type50,
    51 => Type51,
    52 => Type52,
    53 => Type53,
    54 => Type54,
    55 => Type55,
    56 => Type56,
    57 => Type57,
    58 => Type58,
    59 => Type59,
    60 => Type60,
    61 => Type61,
    62 => Type62,
    63 => Type63,
    64 => WarmUp,
}
