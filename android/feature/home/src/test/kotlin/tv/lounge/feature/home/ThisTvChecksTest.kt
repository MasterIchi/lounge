package tv.lounge.feature.home

import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The sums behind the speed test, storage and screen time rows in Settings, This TV. */
@RunWith(RobolectricTestRunner::class)
class ThisTvChecksTest {
    private val context = ApplicationProvider.getApplicationContext<android.content.Context>()

    @Test
    fun aSpeedSaysWhatItIsEnoughFor() {
        // 25 MB in 8 seconds is 25 megabits a second.
        assertEquals(25.0, megabits(25_000_000, 8_000), 0.001)
        assertEquals(0.0, megabits(1_000, 0), 0.0)
        assertEquals(R.string.this_tv_speed_4k, speedVerdict(25.0))
        assertEquals(R.string.this_tv_speed_hd, speedVerdict(12.0))
        assertEquals(R.string.this_tv_speed_sd, speedVerdict(5.0))
        assertEquals(R.string.this_tv_speed_slow, speedVerdict(1.5))
    }

    @Test
    fun aWifiSignalIsAShare() {
        assertEquals(0, signalPercent(-110))
        assertEquals(50, signalPercent(-75))
        assertEquals(100, signalPercent(-40))
    }

    @Test
    fun roomIsLowUnderATenthOrAGigabyte() {
        assertTrue(storageLow(free = 900_000_000, total = 64_000_000_000))
        assertTrue(storageLow(free = 3_000_000_000, total = 32_000_000_000))
        assertFalse(storageLow(free = 8_000_000_000, total = 32_000_000_000))
        assertFalse(storageLow(free = 0, total = 0))
    }

    @Test
    fun sizesAndDurationsAreWrittenShort() {
        assertEquals("1.2 GB", sizeWords(context, 1_200_000_000))
        assertEquals("640 MB", sizeWords(context, 640_000_000))
        assertEquals("3 h 20 min", durationWords(context, 200 * 60_000L))
        assertEquals("45 min", durationWords(context, 45 * 60_000L))
    }
}
