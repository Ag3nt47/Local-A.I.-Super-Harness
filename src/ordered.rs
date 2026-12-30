//! A JSON object that keeps its fields in the order they were added. The
//! `preserve_order` option of serde_json does the same, but an app that embeds
//! this engine would get it for all of its own data as well.
use serde_json::Value;
use std::fmt;

/// `V` has to print itself as JSON, as `Value` and `Object` do.
#[derive(Clone, Debug)]
pub(super) struct Object<V = Value> {
    fields: Vec<(String, V)>,
}

impl Object {
    pub(super) fn new() -> Self {
        Self::of()
    }
}

impl<V> Object<V> {
    /// An object whose values are not plain `Value`s.
    pub(super) fn of() -> Self {
        Self { fields: Vec::new() }
    }

    /// Adds a field. A known name keeps its place and gets the new value.
    pub(super) fn insert(&mut self, name: String, value: V) -> Option<V> {
        match self.fields.iter_mut().find(|(n, _)| *n == name) {
            Some((_, old)) => Some(std::mem::replace(old, value)),
            None => {
                self.fields.push((name, value));
                None
            }
        }
    }

    pub(super) fn get(&self, name: &str) -> Option<&V> {
        self.fields.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    pub(super) fn keys(&self) -> impl Iterator<Item = &String> {
        self.fields.iter().map(|(n, _)| n)
    }

    pub(super) fn len(&self) -> usize {
        self.fields.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }
}

impl<V: fmt::Display> fmt::Display for Object<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{")?;
        for (at, (name, value)) in self.fields.iter().enumerate() {
            let comma = if at > 0 { "," } else { "" };
            write!(f, "{comma}{}:{value}", Value::from(name.as_str()))?;
        }
        f.write_str("}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_stay_in_order() {
        let mut one = Object::new();
        one.insert("z \"q\"".into(), Value::from("a\nb"));
        one.insert("a".into(), Value::from(1.5));
        assert_eq!(
            one.insert("z \"q\"".into(), Value::Null),
            Some(Value::from("a\nb"))
        );
        assert_eq!(one.to_string(), r#"{"z \"q\"":null,"a":1.5}"#);
        assert_eq!(
            (one.len(), one.get("a"), one.is_empty()),
            (2, Some(&Value::from(1.5)), false)
        );
        assert_eq!(one.keys().collect::<Vec<_>>(), ["z \"q\"", "a"]);
        let mut two = Object::of();
        two.insert("in".into(), one);
        assert_eq!(two.to_string(), r#"{"in":{"z \"q\"":null,"a":1.5}}"#);
        assert_eq!(Object::new().to_string(), "{}");
    }
}
