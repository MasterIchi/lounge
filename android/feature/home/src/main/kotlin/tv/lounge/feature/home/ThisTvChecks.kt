package tv.lounge.feature.home

import android.app.AppOpsManager
import android.app.usage.UsageStatsManager
import android.content.Context
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.wifi.WifiInfo
import android.os.Build
import android.os.Environment
import android.os.Process
import android.os.StatFs
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import tv.lounge.design.LoungeIcons
import tv.lounge.design.LoungeTheme
import tv.lounge.power.PowerAction
import tv.lounge.power.PowerSetup
import tv.lounge.power.PowerStatus
import tv.lounge.power.PrivilegedException
import java.net.HttpURLConnection
import java.net.URL
import java.util.Locale
import kotlin.math.roundToInt

/** What the speed test downloads, and the most it reads of it. Cloudflare serves it for this. */
private const val SPEED_TEST_URL = "https://speed.cloudflare.com/__down?bytes=25000000"
private const val SPEED_TEST_MS = 8_000L
private const val WEEK_MS = 7L * 24 * 60 * 60 * 1000
private const val TOP_APPS = 5

/** Asks Android to drop every app's cache, which it does only as far as it needs the room. */
internal const val TRIM_CACHES_COMMAND = "pm trim-caches 999G"

/** The room left for apps on the TV, in bytes, and the room there is in all. */
internal fun storageSpace(): Pair<Long, Long> = runCatching {
    val stat = StatFs(Environment.getDataDirectory().path)
    stat.availableBytes to stat.totalBytes
}.getOrDefault(0L to 0L)

/** A size as the TV's own settings write one: "1.2 GB" or "640 MB". */
internal fun sizeWords(context: Context, bytes: Long): String {
    val mb = bytes / 1_000_000.0
    return if (mb >= 1000) {
        context.getString(R.string.this_tv_size_gb, String.format(Locale.getDefault(), "%.1f", mb / 1000))
    } else {
        context.getString(R.string.this_tv_size_mb, mb.roundToInt().toString())
    }
}

/** Whether the room left is low: under a tenth of it, or under a gigabyte. */
internal fun storageLow(free: Long, total: Long): Boolean = total > 0 && (free * 10 < total || free < 1_000_000_000L)

/**
 * The row in Settings, This TV that says how much room is left and, through Power Setup, frees
 * what apps keep only to start faster.
 */
@Composable
internal fun StorageRow() {
    val context = LocalContext.current
    val resources = LocalResources.current
    val colors = LoungeTheme.colors
    val restarts = LocalRestarts.current
    val power = restarts.power
    val scope = rememberCoroutineScope()
    val status = power?.status?.collectAsStateWithLifecycle()
    val connected = status?.value is PowerStatus.Ready
    var space by remember { mutableStateOf(storageSpace()) }
    var freeing by remember { mutableStateOf(false) }
    var said by remember { mutableStateOf<String?>(null) }
    val (free, total) = space
    SheetRow(
        icon = SettingsGlyphs.Download,
        title = stringResource(R.string.this_tv_storage_title),
        subtitle = said ?: stringResource(if (connected) R.string.this_tv_storage_subtitle else R.string.this_tv_storage_needs_power),
        subtitleLines = WHOLE,
        value = if (freeing) stringResource(R.string.this_tv_storage_freeing) else if (total > 0) stringResource(R.string.this_tv_storage_free, sizeWords(context, free)) else null,
        accent = if (storageLow(free, total)) colors.ember else colors.dust,
        onClick = {
            if (power == null || freeing) return@SheetRow
            if (!connected) return@SheetRow restarts.onPowerSetup()
            freeing = true
            said = null
            scope.launch {
                val before = storageSpace().first
                said = try {
                    val action = PowerAction("trim_caches", resources.getString(R.string.this_tv_storage_title), "", TRIM_CACHES_COMMAND, timeoutMs = 60_000)
                    // Finished in Power Setup's scope, so closing the sheet does not stop it half way.
                    val result = power.finish { power.run(action) }
                    if (result.ok) {
                        space = storageSpace()
                        val freed = space.first - before
                        if (freed > 1_000_000) resources.getString(R.string.this_tv_storage_freed, sizeWords(context, freed)) else resources.getString(R.string.this_tv_storage_nothing)
                    } else {
                        PowerSetup.failureSentence(resources, result.output)
                    }
                } catch (e: PrivilegedException) {
                    e.message ?: resources.getString(R.string.power_control_didnt_work)
                }
                freeing = false
            }
        },
    )
}

/** How good the Wi-Fi signal is, from 0 to 100, or null on another kind of link. */
internal fun wifiSignal(context: Context): Int? = runCatching {
    val cm = context.getSystemService(ConnectivityManager::class.java)
    val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return null
    if (!caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)) return null
    val rssi = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) (caps.transportInfo as? WifiInfo)?.rssi else caps.signalStrength
    rssi?.takeIf { it in -127..0 }?.let { signalPercent(it) }
}.getOrNull()

/** A signal in dBm as a share: -100 and below is none, -50 and above is all of it. */
internal fun signalPercent(rssi: Int): Int = ((rssi + 100) * 2).coerceIn(0, 100)

/** Megabits a second from [bytes] read over [ms]. */
internal fun megabits(bytes: Long, ms: Long): Double = if (ms <= 0) 0.0 else bytes * 8.0 / ms / 1000.0

/** What a speed is enough for. */
internal fun speedVerdict(mbps: Double): Int = when {
    mbps >= 25 -> R.string.this_tv_speed_4k
    mbps >= 10 -> R.string.this_tv_speed_hd
    mbps >= 4 -> R.string.this_tv_speed_sd
    else -> R.string.this_tv_speed_slow
}

/** Downloads the test file for up to [SPEED_TEST_MS] and gives the speed in megabits a second, or null when it failed. */
private suspend fun measureSpeed(): Double? = withContext(Dispatchers.IO) {
    runCatching {
        val connection = URL(SPEED_TEST_URL).openConnection() as HttpURLConnection
        connection.connectTimeout = 5_000
        connection.readTimeout = 5_000
        try {
            connection.inputStream.use { input ->
                val buffer = ByteArray(64 * 1024)
                val start = System.nanoTime()
                var read = 0L
                while (true) {
                    val n = input.read(buffer)
                    if (n < 0) break
                    read += n
                    if ((System.nanoTime() - start) / 1_000_000 >= SPEED_TEST_MS) break
                }
                val ms = (System.nanoTime() - start) / 1_000_000
                megabits(read, ms).takeIf { read > 0 }
            }
        } finally {
            connection.disconnect()
        }
    }.getOrNull()
}

/** The row in Settings, This TV that tests how fast streams can come in, and says what that is enough for. */
@Composable
internal fun SpeedTestRow() {
    val context = LocalContext.current
    val colors = LoungeTheme.colors
    val scope = rememberCoroutineScope()
    val connection by rememberConnection()
    var testing by remember { mutableStateOf(false) }
    var mbps by remember { mutableStateOf<Double?>(null) }
    var failed by remember { mutableStateOf(false) }
    val signal = remember(connection) { wifiSignal(context) }
    SheetRow(
        icon = LoungeIcons.Network,
        title = stringResource(R.string.this_tv_speed_title),
        subtitle = when {
            failed -> stringResource(R.string.this_tv_speed_failed)
            mbps != null -> stringResource(speedVerdict(mbps!!))
            else -> stringResource(R.string.this_tv_speed_subtitle)
        },
        subtitleLines = WHOLE,
        value = when {
            testing -> stringResource(R.string.this_tv_speed_testing)
            mbps != null -> stringResource(R.string.this_tv_speed_mbps, String.format(Locale.getDefault(), "%.0f", mbps))
            signal != null -> stringResource(R.string.this_tv_speed_signal, signal)
            else -> null
        },
        accent = when {
            failed -> colors.ember
            mbps != null -> if (mbps!! >= 10) colors.signal else colors.ember
            else -> colors.dust
        },
        onClick = {
            if (testing || connection.link == Link.None) return@SheetRow
            testing = true
            failed = false
            scope.launch {
                val measured = measureSpeed()
                mbps = measured
                failed = measured == null
                testing = false
                if (measured == null) android.util.Log.w("Lounge", "speed test did not finish")
            }
        },
    )
}

/** Whether Lounge may read how long each app was used. */
internal fun usageAllowed(context: Context): Boolean = runCatching {
    val ops = context.getSystemService(AppOpsManager::class.java)
    val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        ops.unsafeCheckOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), context.packageName)
    } else {
        @Suppress("DEPRECATION")
        ops.checkOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), context.packageName)
    }
    mode == AppOpsManager.MODE_ALLOWED
}.getOrDefault(false)

/** An app and how long it was on screen. */
internal data class AppTime(val label: String, val ms: Long)

/** The apps used most over the last week, most first, leaving out Lounge itself. */
internal fun weekOfUse(context: Context, now: Long = System.currentTimeMillis()): List<AppTime> = runCatching {
    val usm = context.getSystemService(UsageStatsManager::class.java)
    val pm = context.packageManager
    usm.queryAndAggregateUsageStats(now - WEEK_MS, now)
        .filter { (pkg, stats) -> pkg != context.packageName && stats.totalTimeInForeground >= 60_000 }
        .map { (pkg, stats) -> AppTime(appLabel(pm, pkg), stats.totalTimeInForeground) }
        .sortedByDescending { it.ms }
}.getOrDefault(emptyList())

private fun appLabel(pm: PackageManager, pkg: String): String = runCatching {
    pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString()
}.getOrDefault(pkg)

/** "3 h 20 min", or "45 min" under an hour. */
internal fun durationWords(context: Context, ms: Long): String {
    val minutes = ms / 60_000
    return if (minutes >= 60) context.getString(R.string.this_tv_usage_hours, (minutes / 60).toInt(), (minutes % 60).toInt()) else context.getString(R.string.this_tv_usage_minutes, minutes.toInt())
}

/**
 * The row in Settings, This TV that says how long the TV was used over the week and, on OK,
 * which apps took that time. Reading it needs usage access, which Power Setup gives.
 */
@Composable
internal fun ScreenTimeRow() {
    val context = LocalContext.current
    val colors = LoungeTheme.colors
    val restarts = LocalRestarts.current
    var allowed by remember { mutableStateOf(usageAllowed(context)) }
    var apps by remember { mutableStateOf<List<AppTime>?>(null) }
    var open by remember { mutableStateOf(false) }
    LaunchedEffect(allowed) {
        if (allowed) apps = withContext(Dispatchers.IO) { weekOfUse(context) }
    }
    val total = apps?.sumOf { it.ms }
    SheetRow(
        icon = SettingsGlyphs.Clock,
        title = stringResource(R.string.this_tv_usage_title),
        subtitle = stringResource(if (allowed) R.string.this_tv_usage_subtitle else R.string.this_tv_usage_needs_access),
        subtitleLines = WHOLE,
        value = when {
            !allowed -> null
            total == null -> null
            total == 0L -> stringResource(R.string.this_tv_usage_none)
            else -> durationWords(context, total)
        },
        accent = colors.dust,
        onClick = {
            allowed = usageAllowed(context)
            if (!allowed) restarts.onPowerSetup() else open = !open
        },
    )
    val shown = apps.orEmpty().take(TOP_APPS)
    if (open && shown.isNotEmpty()) {
        Column(Modifier.padding(start = 20.dp, top = 4.dp, bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            shown.forEach { app -> DiagLine(app.label, durationWords(context, app.ms)) }
        }
    }
}
