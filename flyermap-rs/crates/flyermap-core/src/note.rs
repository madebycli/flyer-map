//! The note of the v5 model. Its flag, keys and text rule are `fm_domain::note` (Flyer Map 7, Plan 062) and are passed on from here.
pub use fm_domain::note::*;
use serde::{Deserialize, Serialize};

/// `id` is the creation stamp (the note's identity), `rev` the stamp of the latest edit (last writer wins).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub key: String,
    pub area: String,
    pub flag: Option<Flag>,
    pub text: String,
    pub rev: String,
    pub deleted: bool,
    pub by: String,
}
