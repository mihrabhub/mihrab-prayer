// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

import Foundation

extension MobilePrayerInstant {
    /// The seconds from `earlier` to `later`, or nil when one of them has no time.
    public static func - (later: MobilePrayerInstant, earlier: MobilePrayerInstant) -> TimeInterval? {
        guard let a = later.timestampMs, let b = earlier.timestampMs else { return nil }
        return Double(a - b) / 1000
    }

    /// Whether the first moment is before the second. The four comparisons are false when one of them has no time.
    public static func < (a: MobilePrayerInstant, b: MobilePrayerInstant) -> Bool {
        guard let a = a.timestampMs, let b = b.timestampMs else { return false }
        return a < b
    }

    /// Whether the first moment is after the second.
    public static func > (a: MobilePrayerInstant, b: MobilePrayerInstant) -> Bool { b < a }

    /// Whether the first moment is the second or before it.
    public static func <= (a: MobilePrayerInstant, b: MobilePrayerInstant) -> Bool {
        guard let a = a.timestampMs, let b = b.timestampMs else { return false }
        return a <= b
    }

    /// Whether the first moment is the second or after it.
    public static func >= (a: MobilePrayerInstant, b: MobilePrayerInstant) -> Bool { b <= a }
}
