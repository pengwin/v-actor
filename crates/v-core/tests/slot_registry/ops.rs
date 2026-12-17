use proptest::prelude::*;

/// One step of a scripted run against the registry.
#[derive(Debug, Clone, Copy)]
pub enum RegistryOp {
    /// A caller asks for the key. If it becomes the activator, it creates its instance
    /// either at once (`attach_early`) or only when the activation succeeds.
    Request { attach_early: bool },
    /// The activator of a pending request is told how its activation ends.
    Complete { pick: usize, succeed: bool },
    /// The caller of a pending request goes away.
    Cancel { pick: usize },
    /// The live instance is stopped.
    Stop,
    /// A stopping instance finishes.
    Finish,
    /// Garbage collection asks to remove the key.
    Remove,
}

impl RegistryOp {
    /// Strategy generating one arbitrary operation.
    pub fn strategy() -> impl Strategy<Value = Self> {
        prop_oneof![
            3 => any::<bool>().prop_map(|attach_early| Self::Request { attach_early }),
            3 => (0usize..8, any::<bool>())
                .prop_map(|(pick, succeed)| Self::Complete { pick, succeed }),
            2 => (0usize..8).prop_map(|pick| Self::Cancel { pick }),
            2 => Just(Self::Stop),
            2 => Just(Self::Finish),
            1 => Just(Self::Remove),
        ]
    }
}
