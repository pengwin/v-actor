use std::{fmt::Display, sync::Arc};

/// Type alias for `ActorName`.
/// Currently represents a static string
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ActorName {
    name: Arc<str>,
}

impl From<&'static str> for ActorName {
    fn from(name: &'static str) -> Self {
        Self {
            name: Arc::from(name),
        }
    }
}

impl From<String> for ActorName {
    fn from(name: String) -> Self {
        Self {
            name: Arc::from(name),
        }
    }
}

impl Display for ActorName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}

impl ActorName {
    /// Returns the actor name as a string slice
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_actor_name() {
        // arrange
        let name = ActorName::from("TestActor");
        assert_eq!(name.as_str(), "TestActor");
        assert_eq!(name, ActorName::from("TestActor"));
        assert_eq!(name, ActorName::from(String::from("TestActor")));
    }

    #[test]
    fn test_hashmap() {
        // arrange
        let mut map = std::collections::HashMap::new();
        let name1 = ActorName::from("TestActor1");
        let same_as_name1 = ActorName::from("TestActor1");
        let name2 = ActorName::from("TestActor2");

        // act
        map.insert(name1.clone(), 1);
        map.insert(same_as_name1.clone(), 1);
        map.insert(name2.clone(), 2);

        // assert
        assert_eq!(map.get(&name1), Some(&1));
        assert_eq!(map.get(&same_as_name1), Some(&1));
        assert_eq!(map.get(&name2), Some(&2));
    }
}
