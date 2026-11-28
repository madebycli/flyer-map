//! A piece: the houses and street pieces one cell owns, as bytes that name themselves. A house belongs to the cell its centre lies in, a
//! street piece to the cell it starts in, so the pieces of neighbouring cells never hold the same thing twice.
use crate::derive::MapError;
use fm_domain::{map::CellId, Key};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The version of the bytes; a piece of another version is not read.
pub const FORMAT: u8 = 1;

/// How the bytes of every piece of this format begin: `v` is the first field and serde writes the fields in their order. The edge of the
/// server checks only this much of what it is given (reading a dense piece whole costs more than the 10 ms of a free request); every device
/// reads a piece whole when it loads it.
pub const HEAD: &[u8] = b"{\"v\":1,";

/// Do the bytes begin as a piece of this format does?
pub fn looks_like_piece(bytes: &[u8]) -> bool {
    bytes.starts_with(HEAD)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PieceStreet {
    pub key: Key,
    pub name: String,
    pub line: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub path: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PieceHouse {
    pub key: Key,
    pub at: [f64; 2],
    pub ring: Vec<[f64; 2]>,
    /// The street piece it belongs to; it may lie in a neighbouring cell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street: Option<Key>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub number: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addr: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub v: u8,
    pub cell: CellId,
    /// Which derivation made it.
    pub engine: String,
    pub streets: Vec<PieceStreet>,
    pub houses: Vec<PieceHouse>,
}

/// A coordinate to the centimetre: the last digits of a float carry no meaning and must not change a name.
pub fn round(p: [f64; 2]) -> [f64; 2] {
    let r = |x: f64| (x * 1e7).round() / 1e7;
    [r(p[0]), r(p[1])]
}

/// The name of bytes: their SHA-256 in lower-case hex.
pub fn name_of(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

impl Piece {
    /// The bytes of the piece, the same for the same content whatever order it was made in.
    pub fn bytes(&self) -> Vec<u8> {
        let mut piece = self.clone();
        piece.streets.sort_by(|a, b| a.key.cmp(&b.key));
        piece.houses.sort_by(|a, b| a.key.cmp(&b.key));
        for s in &mut piece.streets {
            s.line = s.line.iter().map(|p| round(*p)).collect();
        }
        for h in &mut piece.houses {
            h.at = round(h.at);
            h.ring = h.ring.iter().map(|p| round(*p)).collect();
        }
        serde_json::to_vec(&piece).unwrap_or_default()
    }

    /// The bytes and their name.
    pub fn seal(&self) -> (Vec<u8>, String) {
        let bytes = self.bytes();
        let name = name_of(&bytes);
        (bytes, name)
    }

    /// Read a piece that was loaded by its name: the bytes must be what the name says, and of this format.
    pub fn read(bytes: &[u8], name: &str) -> Result<Piece, MapError> {
        if name_of(bytes) != name {
            return Err(MapError::NotItsName);
        }
        let piece: Piece = serde_json::from_slice(bytes).map_err(|_| MapError::Unreadable)?;
        if piece.v != FORMAT {
            return Err(MapError::Format(piece.v));
        }
        Ok(piece)
    }
}
