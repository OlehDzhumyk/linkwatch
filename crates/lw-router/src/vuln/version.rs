//! Versions of the three product schemes and ranges of them (spec §4.3).
//!
//! A scheme reads the whole text or gives nothing. Two versions of different schemes have no order.

use super::types::Channel;
use chrono::NaiveDate;
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    /// `N.N[.N]`, then `alpha`, `beta` or `rc` with a number.
    Routeros,
    /// `YY.MM.N`, then `-rcN`.
    Openwrt,
    /// `N.N.N`, then ` Build YYYYMMDD`.
    Archer,
}

/// The declaration order is the order of the versions: a release is above its release candidates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Alpha(u32),
    Beta(u32),
    Rc(u32),
    Release,
}

/// It has no `PartialEq` and no `PartialOrd` on purpose: [`Version::compare`] can have no result.
#[derive(Debug, Clone)]
pub struct Version {
    text: String,
    scheme: Scheme,
    numbers: [u32; 3],
    stage: Stage,
    build: Option<NaiveDate>,
}

impl Version {
    /// A version of NVD or CNA data. A channel suffix does not parse here.
    pub fn parse(scheme: Scheme, text: &str) -> Option<Self> {
        let (numbers, stage, build) = match scheme {
            Scheme::Routeros => parse_routeros(text)?,
            Scheme::Openwrt => parse_openwrt(text)?,
            Scheme::Archer => parse_archer(text)?,
        };
        Some(Self { text: text.to_string(), scheme, numbers, stage, build })
    }

    /// The CPE fields `version` and `update` as one version. Each `update` that is not listed does not parse.
    pub fn from_cpe(scheme: Scheme, version: &str, update: &str) -> Option<Self> {
        if matches!(update, "-" | "*") {
            return Self::parse(scheme, version);
        }
        let text = match scheme {
            // Without this check "7.1" with the update "5" is 7.15.
            Scheme::Routeros => stage_of(update).map(|_| format!("{version}{update}"))?,
            Scheme::Openwrt => format!("{version}-{update}"),
            Scheme::Archer => {
                let date = update.strip_prefix("build_").or_else(|| update.strip_prefix("build"))?;
                format!("{version} Build {date}")
            }
        };
        // The version field alone is a plain version, so the update field states the whole suffix.
        Self::parse(scheme, version).filter(|v| v.is_release() && v.build.is_none())?;
        Self::parse(scheme, &text)
    }

    /// `None`: the two versions have no order. Their schemes differ, or their numbers are equal
    /// and a build date is absent (Archer: NVD drops the build date of a bound).
    pub fn compare(&self, other: &Self) -> Option<Ordering> {
        if self.scheme != other.scheme {
            return None;
        }
        let order = (self.numbers, self.stage).cmp(&(other.numbers, other.stage));
        if self.scheme != Scheme::Archer || order != Ordering::Equal {
            return Some(order);
        }
        Some(self.build?.cmp(&other.build?))
    }

    /// Not a pre-release.
    pub fn is_release(&self) -> bool {
        self.stage == Stage::Release
    }

    /// The first number: a change of it is a new major version.
    pub fn major(&self) -> u32 {
        self.numbers[0]
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// A total order to sort versions of one scheme. It proves nothing about a range: use [`Self::compare`].
    pub fn sort_key(&self) -> impl Ord + use<> {
        (self.numbers, self.stage, self.build)
    }
}

/// The parts of a parsed text.
type Parts = ([u32; 3], Stage, Option<NaiveDate>);

/// A number without a sign and without a leading zero: `7.05` can be `7.5` or `7.50`, so it does not parse.
fn number(text: &str) -> Option<u32> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    (digits && (text == "0" || !text.starts_with('0'))).then(|| text.parse().ok())?
}

fn parse_routeros(text: &str) -> Option<Parts> {
    let end = text.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(text.len());
    let (numbers, suffix) = text.split_at(end);
    let stage = match suffix {
        "" => Stage::Release,
        _ => stage_of(suffix)?,
    };
    let parts = numbers.split('.').map(number).collect::<Option<Vec<_>>>()?;
    let numbers = match parts[..] {
        [a, b] => [a, b, 0],
        [a, b, c] => [a, b, c],
        _ => return None,
    };
    Some((numbers, stage, None))
}

fn stage_of(suffix: &str) -> Option<Stage> {
    if let Some(n) = suffix.strip_prefix("alpha") {
        return number(n).map(Stage::Alpha);
    }
    if let Some(n) = suffix.strip_prefix("beta") {
        return number(n).map(Stage::Beta);
    }
    number(suffix.strip_prefix("rc")?).map(Stage::Rc)
}

fn parse_openwrt(text: &str) -> Option<Parts> {
    let (numbers, stage) = match text.split_once('-') {
        Some((numbers, suffix)) => (numbers, Stage::Rc(number(suffix.strip_prefix("rc")?)?)),
        None => (text, Stage::Release),
    };
    let mut parts = numbers.split('.');
    let (year, month, patch) = (two_digits(parts.next()?)?, two_digits(parts.next()?)?, number(parts.next()?)?);
    parts.next().is_none().then_some(([year, month, patch], stage, None))
}

/// The year and the month of an OpenWrt version always have two digits.
fn two_digits(text: &str) -> Option<u32> {
    (text.len() == 2 && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok())?
}

fn parse_archer(text: &str) -> Option<Parts> {
    let (numbers, build) = match text.split_once(" Build ") {
        Some((numbers, date)) => (numbers, Some(build_date(date)?)),
        None => (text, None),
    };
    let parts = numbers.split('.').map(number).collect::<Option<Vec<_>>>()?;
    let &[a, b, c] = parts.as_slice() else {
        return None;
    };
    Some(([a, b, c], Stage::Release, build))
}

/// `YYYYMMDD`, and a day that exists.
fn build_date(text: &str) -> Option<NaiveDate> {
    if text.len() != 8 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    NaiveDate::from_ymd_opt(text[..4].parse().ok()?, text[4..6].parse().ok()?, text[6..].parse().ok()?)
}

/// The firmware of the router: the only text that can have a channel suffix.
#[derive(Debug, Clone)]
pub struct Firmware {
    pub version: Version,
    /// Always `None` for a scheme without channels, and when the printed and the picked channel differ.
    pub channel: Option<Channel>,
    /// The spec table "Plain release". Only such a firmware can be "not affected".
    pub plain_release: bool,
    testing: bool,
}

impl Firmware {
    pub fn parse(scheme: Scheme, text: &str, picked: Option<Channel>) -> Option<Self> {
        let text = text.trim();
        if scheme != Scheme::Routeros {
            let version = Version::parse(scheme, text)?;
            let plain_release = version.is_release();
            return Some(Self { version, channel: None, plain_release, testing: false });
        }
        let (number, printed) = match text.split_once(" (") {
            Some((number, rest)) => (number, Some(Channel::from_printed(rest.strip_suffix(')')?)?)),
            None => (text, None),
        };
        let version = Version::parse(scheme, number)?;
        let testing = [printed, picked].contains(&Some(Channel::Testing));
        let channel = match (printed, picked) {
            (Some(a), Some(b)) => (a == b).then_some(a),
            (a, b) => a.or(b),
        };
        let plain_release = version.is_release() && !testing;
        Some(Self { version, channel, plain_release, testing })
    }

    /// Another version on the channel of this firmware (the candidates of spec §4.6).
    pub fn with_version(&self, version: Version) -> Self {
        let plain_release = version.is_release() && !self.testing;
        Self { version, plain_release, ..*self }
    }
}

#[derive(Debug, Clone)]
pub struct Bound {
    pub version: Version,
    pub inclusive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Below,
    Inside,
    Above,
}

/// A range with an upper bound that is not empty and not inverted: [`Range::new`] makes no other one.
#[derive(Debug, Clone)]
pub struct Range {
    lower: Option<Bound>,
    upper: Bound,
}

impl Range {
    /// `lower` `None` means "from the first version".
    pub fn new(lower: Option<Bound>, upper: Bound) -> Option<Self> {
        if let Some(low) = &lower {
            let holds_a_version = match low.version.compare(&upper.version)? {
                Ordering::Less => true,
                Ordering::Equal => low.inclusive && upper.inclusive,
                Ordering::Greater => false,
            };
            if !holds_a_version {
                return None;
            }
        }
        Some(Self { lower, upper })
    }

    /// `None`: a comparison with a bound has no result.
    pub fn position(&self, version: &Version) -> Option<Position> {
        let above = match version.compare(&self.upper.version)? {
            Ordering::Less => false,
            Ordering::Equal => !self.upper.inclusive,
            Ordering::Greater => true,
        };
        let below = match &self.lower {
            None => false,
            Some(low) => match version.compare(&low.version)? {
                Ordering::Less => true,
                Ordering::Equal => !low.inclusive,
                Ordering::Greater => false,
            },
        };
        Some(match (below, above) {
            (true, _) => Position::Below,
            (_, true) => Position::Above,
            _ => Position::Inside,
        })
    }

    pub fn upper(&self) -> &Bound {
        &self.upper
    }
}

#[cfg(test)]
mod tests;
