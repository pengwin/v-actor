/// Generates name type struct.
#[macro_export]
macro_rules! generate_name_struct {
    ($struct_name:ident) => {
        /// Type for `ActorName`.
        #[derive(
            Clone, PartialEq, Eq, PartialOrd, Ord, Hash, ::serde::Serialize, ::serde::Deserialize,
        )]
        pub struct $struct_name(pub $crate::utils::ArcStr);

        impl $struct_name {
            /// Creates a new [`$struct_name`].
            #[must_use]
            pub fn new(name: &str) -> Self {
                Self($crate::utils::ArcStr::from(name))
            }

            /// Returns self as a string slice.
            #[must_use]
            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
        }

        impl std::fmt::Debug for $struct_name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}({})", stringify!($struct_name), self.0)
            }
        }

        impl std::fmt::Display for $struct_name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0)
            }
        }

        impl From<&str> for $struct_name {
            fn from(name: &str) -> Self {
                Self::new(name)
            }
        }

        impl From<String> for $struct_name {
            fn from(name: String) -> Self {
                Self::new(&name)
            }
        }

        impl $crate::virtual_actor::ActorId for $struct_name {}
    };
}

pub use generate_name_struct as name_type;
