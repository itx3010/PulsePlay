package com.pulseplay.android.data.updater

import android.Manifest
import android.annotation.SuppressLint
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import com.pulseplay.android.MainActivity
import com.pulseplay.android.R

object UpdateNotifier {
    const val CHANNEL_ID = "pulseplay_updates"
    const val NOTIFICATION_ID = 43821
    const val EXTRA_OPEN_UPDATE_DIALOG = "open_update_dialog"

    private const val PREFS_NAME = "pulseplay_update_notifier"
    private const val KEY_LAST_NOTIFIED_VERSION = "last_notified_version"

    fun shouldNotifyVersion(lastNotifiedVersion: String?, candidateVersion: String): Boolean {
        val clean = candidateVersion.trim()
        if (clean.isEmpty()) return false
        return lastNotifiedVersion?.trim() != clean
    }

    fun formatNotificationBody(releaseNotes: String): String {
        val first = AppUpdater.parseReleaseNotesHighlights(releaseNotes, maxItems = 1).firstOrNull()
        return first ?: "Tap to see What's New and update PulsePlay."
    }

    fun ensureChannel(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
        val channel = NotificationChannel(
            CHANNEL_ID,
            "App Updates",
            NotificationManager.IMPORTANCE_DEFAULT
        ).apply {
            description = "Notifies when a new PulsePlay update is available."
        }
        manager.createNotificationChannel(channel)
    }

    @SuppressLint("MissingPermission")
    fun notifyIfNewVersion(context: Context, version: String, releaseNotes: String): Boolean {
        val cleanVersion = version.trim()
        if (cleanVersion.isEmpty()) return false

        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val lastNotified = prefs.getString(KEY_LAST_NOTIFIED_VERSION, null)
        if (!shouldNotifyVersion(lastNotified, cleanVersion)) return false

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.POST_NOTIFICATIONS
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) return false
        }

        ensureChannel(context)

        val tapIntent = Intent(context, MainActivity::class.java).apply {
            putExtra(EXTRA_OPEN_UPDATE_DIALOG, true)
            addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        }
        val pendingIntent = PendingIntent.getActivity(
            context,
            NOTIFICATION_ID,
            tapIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val body = formatNotificationBody(releaseNotes)
        val notification = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat_pulse)
            .setContentTitle("PulsePlay v$cleanVersion is available")
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
            .setAutoCancel(true)
            .setContentIntent(pendingIntent)
            .build()

        val posted = runCatching {
            NotificationManagerCompat.from(context).notify(NOTIFICATION_ID, notification)
            true
        }.getOrDefault(false)

        if (posted) {
            prefs.edit().putString(KEY_LAST_NOTIFIED_VERSION, cleanVersion).apply()
        }
        return posted
    }

    fun cancelNotification(context: Context) {
        runCatching {
            NotificationManagerCompat.from(context).cancel(NOTIFICATION_ID)
        }
    }
}
