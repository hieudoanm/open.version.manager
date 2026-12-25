use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

/// A parsed version string supporting `major.minor.patch` with optional
/// pre-release/build suffixes, compared numerically per component.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Version {
    pub raw: String,
    parts: Vec<u64>,
}

impl Version {
    pub fn parse(raw: &str) -> Result<Self, VersionError> {
        let raw = raw.trim().trim_start_matches('v').to_string();
        if raw.is_empty() {
            return Err(VersionError::Empty);
        }
        let core = raw.split(['-', '+']).next().unwrap_or("");
        if core.is_empty() {
            return Err(VersionError::Empty);
        }
        let mut parts = Vec::new();
        for piece in core.split('.') {
            if piece.is_empty() || !piece.bytes().all(|b| b.is_ascii_digit()) {
                return Err(VersionError::Invalid(raw.clone()));
            }
            parts.push(
                piece
                    .parse::<u64>()
                    .map_err(|_| VersionError::Invalid(raw.clone()))?,
            );
        }
        Ok(Self { raw, parts })
    }

    /// Whether `self` satisfies a requirement like `22`, `22.14`, `>=20`,
    /// `~3.12` or an exact `3.13.1`. A bare version matches the same release
    /// line (`22` matches any `22.x.y`); `>=` and `~` are ordering operators.
    pub fn satisfies(&self, req: &str) -> bool {
        let req = req.trim().trim_start_matches('v');
        if let Some(stripped) = req.strip_prefix(">=") {
            let Ok(target) = Version::parse(stripped) else {
                return false;
            };
            return self.cmp_prefix(&target) != Ordering::Less;
        }
        if let Some(stripped) = req.strip_prefix('~') {
            let Ok(target) = Version::parse(stripped) else {
                return false;
            };
            let major_ok = self.parts.first() == target.parts.first();
            let minor_ok = target
                .parts
                .get(1)
                .is_none_or(|m| self.parts.get(1) == Some(m));
            return major_ok && minor_ok && self.cmp_prefix(&target) != Ordering::Less;
        }
        match Version::parse(req) {
            Ok(target) => self.prefix_eq(&target),
            Err(_) => false,
        }
    }

    /// Whether the components present in `other` are equal in `self`
    /// (`22.14.0` prefix-equals `22.14` and `22`, but not `21`).
    fn prefix_eq(&self, other: &Version) -> bool {
        other
            .parts
            .iter()
            .enumerate()
            .all(|(i, b)| self.parts.get(i) == Some(b))
    }

    /// Compare only the components present in `other` (prefix comparison).
    fn cmp_prefix(&self, other: &Version) -> Ordering {
        for i in 0..other.parts.len().max(self.parts.len()) {
            let a = self.parts.get(i).copied().unwrap_or(0);
            let b = other.parts.get(i).copied().unwrap_or(0);
            match a.cmp(&b) {
                Ordering::Equal => {}
                ord => return ord,
            }
        }
        Ordering::Equal
    }
}

impl FromStr for Version {
    type Err = VersionError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        for i in 0..self.parts.len().max(other.parts.len()) {
            let a = self.parts.get(i).copied().unwrap_or(0);
            let b = other.parts.get(i).copied().unwrap_or(0);
            match a.cmp(&b) {
                Ordering::Equal => {}
                ord => return ord,
            }
        }
        Ordering::Equal
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum VersionError {
    #[error("empty version string")]
    Empty,
    #[error("invalid version: {0}")]
    Invalid(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_orders() {
        assert!(Version::parse("v22.14.0").unwrap() > Version::parse("20.18.1").unwrap());
        assert!(Version::parse("3.13").unwrap() < Version::parse("3.13.1").unwrap());
        assert!(Version::parse("1.0.0-rc.1").is_ok());
        assert!(Version::parse("").is_err());
        assert!(Version::parse("x.y").is_err());
    }

    #[test]
    fn satisfies_requirements() {
        let v = Version::parse("22.14.0").unwrap();
        assert!(v.satisfies("22"));
        assert!(v.satisfies("22.14"));
        assert!(v.satisfies("22.14.0"));
        assert!(v.satisfies(">=20"));
        assert!(!v.satisfies(">=23"));
        assert!(v.satisfies("~22.14"));
        assert!(!v.satisfies("~22.15"));
        assert!(!v.satisfies("21"));
    }
}
