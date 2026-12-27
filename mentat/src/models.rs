//! The models that a program can answer with, and how hard each can be told to
//! think. The programs list them, and no model is asked for it.

/// A model of the plan that a program is signed in to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    /// The program's name for it, which goes into the setup of a chat.
    pub id: String,
    /// Its name as people read it, such as `Opus 5.6`.
    pub name: String,
    /// What it is for, in its maker's words.
    pub about: String,
    /// How hard it can be told to think, from the least to the most, in the
    /// program's words. Empty when it cannot be told.
    pub efforts: Vec<String>,
    /// Whether it is the one that answers when none is named.
    pub usual: bool,
    /// Whether the program lists it apart from the others, as an earlier one.
    pub earlier: bool,
}
