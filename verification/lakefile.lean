import Lake
open Lake DSL

package v_actor_verification where
  version := v!"0.1.0"

require aeneas from git
  "https://github.com/AeneasVerif/aeneas.git" @ "b89ab1eb38812ae8d668fae9974bbb92ca3eb37f" / "backends/lean"

@[default_target]
lean_lib VVerifiedCore

@[default_target]
lean_lib VVerifiedRuntime

@[default_target]
lean_lib VVerifiedCluster

@[default_target]
lean_lib Proofs

@[default_target]
lean_lib LifecycleProofs

@[default_target]
lean_lib RegistrySlotProofs

@[default_target]
lean_lib SlotSystemProofs

@[default_target]
lean_lib InterleavingProofs

@[default_target]
lean_lib PollAndRetryProofs

@[default_target]
lean_lib GcProofs

@[default_target]
lean_lib ShutdownProofs

@[default_target]
lean_lib DirectoryProofs

@[default_target]
lean_lib ClusterProofs

-- The step lemmas of `ClusterEpochProofs`, one file per shape of the state, checked in parallel.
lean_lib ClusterEpoch where
  globs := #[.submodules `ClusterEpoch]

@[default_target]
lean_lib ClusterEpochProofs
