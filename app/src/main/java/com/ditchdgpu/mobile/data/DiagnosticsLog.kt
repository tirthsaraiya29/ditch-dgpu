package com.ditchdgpu.mobile.data

import android.content.Context
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.CopyOnWriteArrayList
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

data class LogEntry(
    val timestampMs: Long,
    val level: String,
    val tag: String,
    val message: String,
)

data class NetworkLogEntry(
    val timestampMs: Long,
    val method: String,
    val path: String,
    val statusCode: Int,
    val durationMs: Long,
    val error: String? = null,
)

object DiagnosticsLog {
    private const val MAX_ENTRIES = 250
    @Volatile
    var enabled: Boolean = true

    private val appLogs = CopyOnWriteArrayList<LogEntry>()
    private val netLogs = CopyOnWriteArrayList<NetworkLogEntry>()

    fun record(level: String, tag: String, message: String) {
        if (!enabled) return
        appLogs.add(LogEntry(System.currentTimeMillis(), level, tag, message))
        while (appLogs.size > MAX_ENTRIES) {
            appLogs.removeAt(0)
        }
    }

    fun recordNetwork(method: String, path: String, statusCode: Int, durationMs: Long, error: String? = null) {
        if (!enabled) return
        netLogs.add(NetworkLogEntry(System.currentTimeMillis(), method, path, statusCode, durationMs, error))
        while (netLogs.size > MAX_ENTRIES) {
            netLogs.removeAt(0)
        }
    }

    fun snapshotLogs(): List<LogEntry> = appLogs.toList()
    fun snapshotNetwork(): List<NetworkLogEntry> = netLogs.toList()

    fun exportZip(context: Context, serverId: String, hostUrl: String): File {
        val dir = File(context.cacheDir, "diagnostics")
        dir.mkdirs()
        val zipFile = File(dir, "ditch-diagnostics-${System.currentTimeMillis()}.zip")
        val fmt = SimpleDateFormat("yyyy-MM-dd HH:mm:ss.SSS", Locale.US)
        ZipOutputStream(zipFile.outputStream().buffered()).use { zos ->
            zos.putNextEntry(ZipEntry("device.txt"))
            val deviceText = buildString {
                appendLine("server_id=$serverId")
                appendLine("host_url=$hostUrl")
                appendLine("android_sdk=${android.os.Build.VERSION.SDK_INT}")
                appendLine("model=${android.os.Build.MODEL}")
                appendLine("exported_at=${fmt.format(Date())}")
            }
            zos.write(deviceText.toByteArray())
            zos.closeEntry()

            zos.putNextEntry(ZipEntry("app.log"))
            val appText = appLogs.joinToString("\n") {
                "${fmt.format(Date(it.timestampMs))} [${it.level}] ${it.tag}: ${it.message}"
            }
            zos.write(appText.toByteArray())
            zos.closeEntry()

            zos.putNextEntry(ZipEntry("network.log"))
            val netText = netLogs.joinToString("\n") {
                "${fmt.format(Date(it.timestampMs))} ${it.method} ${it.path} -> ${it.statusCode} (${it.durationMs}ms)${it.error?.let { e -> " err=$e" } ?: ""}"
            }
            zos.write(netText.toByteArray())
            zos.closeEntry()
        }
        return zipFile
    }
}
