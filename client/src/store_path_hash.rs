use std::str::FromStr;
use thiserror::Error;

// 型レベルで正しいことを保証したいよねという用途
// /nix/storeや、.narinfoのような定型は含まれず、ただのハッシュだけ
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StorePathHash(String);

#[derive(Debug, Error)]
#[error("invalid Nix store path hash")]
pub struct InvalidStorePathHash;

impl StorePathHash {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for StorePathHash {
    type Err = InvalidStorePathHash;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        const NIX_BASE32: &'static [u8; 32] = b"0123456789abcdfghijklmnpqrsvwxyz";

        if value.len() != 32 || !value.bytes().all(|byte| NIX_BASE32.contains(&byte)) {
            return Err(InvalidStorePathHash);
        }

        Ok(Self(value.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::{InvalidStorePathHash, StorePathHash};

    #[test]
    fn parses_a_valid_nix_store_path_hash() {
        let value = "0123456789abcdfghijklmnpqrsvwxyz";
        let hash: StorePathHash = value.parse().unwrap();

        assert_eq!(hash.0, value);
    }

    #[test]
    fn rejects_hashes_with_the_wrong_length() {
        for length in [31, 33] {
            let value = "0".repeat(length);

            assert!(matches!(
                value.parse::<StorePathHash>(),
                Err(InvalidStorePathHash)
            ));
        }
    }

    #[test]
    fn rejects_characters_outside_the_nix_base32_alphabet() {
        for invalid in ['e', 'o', 't', 'u', 'A', '-'] {
            let value = format!("{}{invalid}", "0".repeat(31));

            assert!(
                matches!(value.parse::<StorePathHash>(), Err(InvalidStorePathHash)),
                "accepted {invalid:?}"
            );
        }
    }
}
