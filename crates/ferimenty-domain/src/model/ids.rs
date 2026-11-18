use serde::{Deserialize, Serialize};

macro_rules! string_id {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            pub fn new(s: impl Into<String>) -> Self { Self(s.into()) }
            pub fn as_str(&self) -> &str { &self.0 }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.0) }
        }
    };
}

string_id!(/// UUID v4.
    ProjectId);
string_id!(/// "b01".."bNN"; los manuales usan el siguiente número libre; NUNCA se reutiliza ni renumera.
    BeatId);
string_id!(/// UUID v4.
    JobId);

impl BeatId {
    /// "b07" -> "s07".
    pub fn scene_id(&self) -> String {
        match self.0.strip_prefix('b') {
            Some(rest) => format!("s{rest}"),
            None => format!("s{}", self.0),
        }
    }

    /// Id de beat a partir de un contador ("b01", "b12", "b100").
    pub fn from_counter(n: u32) -> Self {
        Self(format!("b{n:02}"))
    }
}
