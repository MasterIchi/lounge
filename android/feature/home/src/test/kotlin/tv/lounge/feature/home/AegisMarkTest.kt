package tv.lounge.feature.home

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import tv.lounge.design.LoungeTheme
import java.io.File

/** The animated logo: dark before it begins, drawn in by its end. Frames go to AEGIS_FRAMES when it names a folder. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(qualifiers = "w1920dp-h1080dp-land-mdpi")
class AegisMarkTest {
    @get:Rule val rule = createComposeRule()

    private fun lit(): Int {
        val bitmap = rule.onNodeWithTag("logo").captureToImage().asAndroidBitmap()
        var lit = 0
        for (x in 0 until bitmap.width step 2) for (y in 0 until bitmap.height step 2) {
            val p = bitmap.getPixel(x, y)
            if ((p shr 16 and 0xff) + (p shr 8 and 0xff) + (p and 0xff) > 240) lit++
        }
        return lit
    }

    @Test
    fun theLogoDrawsInAndComesToRest() {
        rule.mainClock.autoAdvance = false
        rule.setContent {
            LoungeTheme {
                Box(Modifier.testTag("logo").background(Color(0xFF0B0F14)).padding(24.dp)) {
                    AegisLockup(markHeight = 132.dp, gap = 42.dp, style = LoungeTheme.typography.displayXl.copy(fontSize = 90.sp, lineHeight = 90.sp), color = LoungeTheme.colors.limelight, loop = true)
                }
            }
        }
        val dir = System.getenv("AEGIS_FRAMES")?.let { File(it).apply { mkdirs() } }
        val early = lit()
        var rest = 0
        for (i in 0 until 60) {
            rule.mainClock.advanceTimeBy(100)
            if (i == 39) rest = lit()
            dir?.let { d -> File(d, "f%03d.png".format(i)).outputStream().use { rule.onNodeWithTag("logo").captureToImage().asAndroidBitmap().compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) } }
        }
        assertTrue("dark at the start ($early) and lit once drawn ($rest)", rest > early * 4 + 100)
    }
}
