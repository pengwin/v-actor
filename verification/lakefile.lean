import Lake
open Lake DSL

package v_actor_verification where
  version := v!"0.1.0"

require aeneas from git
  "https://github.com/AeneasVerif/aeneas.git" @ "b89ab1eb38812ae8d668fae9974bbb92ca3eb37f" / "backends/lean"

@[default_target]
lean_lib VRoundRobin

@[default_target]
lean_lib VActorLifecycle

@[default_target]
lean_lib Proofs

@[default_target]
lean_lib LifecycleProofs
