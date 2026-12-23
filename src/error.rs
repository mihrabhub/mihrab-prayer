// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Typed error definitions for `mihrab-prayer`.

use std::fmt;

/// Errors returned by prayer-time calculations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrayerError {
    /// Latitude outside `[-90, 90]` or longitude outside `[-180, 180]`, or non-finite values.
    InvalidCoordinates {
        /// The latitude given.
        lat: String,
        /// The longitude given.
        lng: String,
    },
    /// Invalid Gregorian date or date range (`start > end`).
    InvalidDate(String),
    /// Unknown or malformed IANA time zone identifier.
    InvalidTimeZone(String),
    /// Requested calibrated-only mode for a country without a calibrated rule profile.
    UnsupportedCountry(String),
    /// None of the methods named in `use` covers the place.
    NotCovered {
        /// The country code, or empty when the place has none.
        country: String,
        /// The methods, in order.
        methods: Vec<String>,
    },
    /// Invalid astronomical parameter (e.g. non-finite angle, negative elevation coefficient).
    InvalidParameter(String),
    /// Unexpected internal error from an underlying solver.
    Internal(String),
}

impl fmt::Display for PrayerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCoordinates { lat, lng } => {
                write!(f, "invalid coordinates (lat={lat}, lng={lng})")
            }
            Self::InvalidDate(msg) => write!(f, "invalid date: {msg}"),
            Self::InvalidTimeZone(tz) => write!(f, "unknown IANA time zone: `{tz}`"),
            Self::UnsupportedCountry(cc) => write!(f, "no calibrated profile for country `{cc}`"),
            Self::NotCovered { country, methods } => {
                let list = methods.join(", ");
                if country.is_empty() {
                    write!(f, "{list}: needs a country code; give the place one, or add a method that covers every place (like \"mwl\") at the end of use")
                } else {
                    write!(f, "{list}: does not cover this place in {country}; add a method that covers every place (like \"mwl\") at the end of use")
                }
            }
            Self::InvalidParameter(msg) => write!(f, "invalid calculation parameter: {msg}"),
            Self::Internal(msg) => write!(f, "calculation error: {msg}"),
        }
    }
}

impl std::error::Error for PrayerError {}
