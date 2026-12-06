use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Debug, PartialEq)]
// Nice hack for integer-tagged enums: https://github.com/serde-rs/serde/issues/745#issuecomment-1924601382
pub struct MetaVersion<const V: u64>;

impl<const V: u64> MetaVersion<V> {
    pub const ERROR: &'static str = "Invalid Bittorrent version";
}

impl<const V: u64> PartialEq<MetaVersion<V>> for u64 {
    fn eq(&self, _: &MetaVersion<V>) -> bool {
        V == *self
    }
}

impl<const V: u64> Serialize for MetaVersion<V> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u64(V)
    }
}

impl<'de, const V: u64> Deserialize<'de> for MetaVersion<V> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = u64::deserialize(deserializer)?;
        if value == V {
            Ok(MetaVersion::<V>)
        } else {
            Err(serde::de::Error::custom(Self::ERROR))
        }
    }
}
