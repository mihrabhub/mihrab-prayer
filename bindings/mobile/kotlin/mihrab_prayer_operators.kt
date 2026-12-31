// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

package uniffi.mihrab_prayer_mobile

import java.time.Duration

private val MobilePrayerInstant.ms: Long
    get() = timestampMs ?: throw IllegalStateException("PrayerInstant has no time (\"--:--\")")

/** The time from [other] to this one. Throws an [IllegalStateException] when one of them has no time. */
operator fun MobilePrayerInstant.minus(other: MobilePrayerInstant): Duration = Duration.ofMillis(ms - other.ms)

/** `<`, `<=`, `>` and `>=` by the moment. Throws an [IllegalStateException] when one of them has no time. */
operator fun MobilePrayerInstant.compareTo(other: MobilePrayerInstant): Int = ms.compareTo(other.ms)
