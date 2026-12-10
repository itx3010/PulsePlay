package com.pulseplay.android.ui.screens

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.text.TextPaint
import android.text.TextUtils
import androidx.compose.ui.graphics.toArgb
import androidx.core.content.FileProvider
import com.pulseplay.android.data.stats.ListeningStatsEngine
import com.pulseplay.android.data.stats.ListeningStatsSummary
import com.pulseplay.android.data.updater.AppUpdater
import com.pulseplay.android.ui.theme.PulseThemeSpec
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream
import java.util.Locale

object WrappedShareCardRenderer {
    const val CARD_WIDTH = 1080
    const val CARD_HEIGHT = 1350

    fun renderBitmap(summary: ListeningStatsSummary, theme: PulseThemeSpec): Bitmap {
        val bmp = Bitmap.createBitmap(CARD_WIDTH, CARD_HEIGHT, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)

        val bgOuter = theme.bgOuter.toArgb()
        val bgCard = theme.bgCard.copy(alpha = 0.94f).toArgb()
        val accent = theme.accent.toArgb()
        val secondary = theme.secondary.toArgb()
        val textPrimary = theme.textPrimary.toArgb()
        val textSecondary = theme.textSecondary.toArgb()
        val textMuted = theme.textMuted.toArgb()
        val stroke = theme.strokeStrong.toArgb()

        val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG)
        bgPaint.color = bgOuter
        canvas.drawRect(0f, 0f, CARD_WIDTH.toFloat(), CARD_HEIGHT.toFloat(), bgPaint)

        val topGlow = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = RadialGradient(
                CARD_WIDTH * 0.18f,
                CARD_HEIGHT * 0.10f,
                580f,
                intArrayOf(theme.accent.copy(alpha = 0.34f).toArgb(), 0x00000000),
                floatArrayOf(0f, 1f),
                Shader.TileMode.CLAMP
            )
        }
        canvas.drawRect(0f, 0f, CARD_WIDTH.toFloat(), CARD_HEIGHT.toFloat(), topGlow)

        val bottomGlow = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = RadialGradient(
                CARD_WIDTH * 0.86f,
                CARD_HEIGHT * 0.82f,
                520f,
                intArrayOf(theme.secondary.copy(alpha = 0.24f).toArgb(), 0x00000000),
                floatArrayOf(0f, 1f),
                Shader.TileMode.CLAMP
            )
        }
        canvas.drawRect(0f, 0f, CARD_WIDTH.toFloat(), CARD_HEIGHT.toFloat(), bottomGlow)

        val pad = 64f
        val contentWidth = CARD_WIDTH - pad * 2f

        val dotPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = accent }
        canvas.drawCircle(pad + 14f, 88f, 12f, dotPaint)

        val brandPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textPrimary
            textSize = 32f
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
            letterSpacing = 0.08f
        }
        canvas.drawText("PULSEPLAY WRAPPED", pad + 40f, 99f, brandPaint)

        val pillText = summary.range.label.uppercase(Locale.US)
        val pillTextPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = theme.accentFg.toArgb()
            textSize = 24f
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
            letterSpacing = 0.06f
        }
        val pillW = pillTextPaint.measureText(pillText) + 48f
        val pillRect = RectF(CARD_WIDTH - pad - pillW, 60f, CARD_WIDTH - pad, 114f)
        val pillBgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = accent }
        canvas.drawRoundRect(pillRect, 27f, 27f, pillBgPaint)
        canvas.drawText(pillText, pillRect.left + 24f, pillRect.top + 36f, pillTextPaint)

        val kickerPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textSecondary
            textSize = 26f
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.NORMAL)
        }
        canvas.drawText("TOTAL LISTENING TIME", pad, 186f, kickerPaint)

        val heroPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textPrimary
            textSize = 104f
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
        }
        canvas.drawText(
            ListeningStatsEngine.formatListeningTime(summary.totalSeconds),
            pad,
            290f,
            heroPaint
        )

        val subHeroPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textSecondary
            textSize = 28f
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.NORMAL)
        }
        canvas.drawText(
            "${summary.uniqueTracks} tracks · ${summary.uniqueArtists} artists · ${theme.name}",
            pad,
            338f,
            subHeroPaint
        )

        val cardBgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = bgCard }
        val cardStrokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = stroke
            style = Paint.Style.STROKE
            strokeWidth = 2f
        }

        val kpiTop = 374f
        val kpiHeight = 134f
        val kpiGap = 20f
        val kpiWidth = (contentWidth - kpiGap * 2f) / 3f
        val kpis = listOf(
            Triple("PLAYS", summary.totalPlays.toString(), "${summary.uniqueTracks} unique"),
            Triple("STREAK", "${summary.currentStreakDays}d", "Best ${summary.longestStreakDays}d"),
            Triple("PEAK HOUR", ListeningStatsEngine.formatPeakHour(summary.peakHour), "Local time")
        )

        val kpiLabelPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textMuted
            textSize = 20f
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
            letterSpacing = 0.06f
        }
        val kpiValuePaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textPrimary
            textSize = 44f
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
        }
        val kpiSubPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textSecondary
            textSize = 21f
        }

        kpis.forEachIndexed { idx, (label, value, sub) ->
            val left = pad + idx * (kpiWidth + kpiGap)
            val rect = RectF(left, kpiTop, left + kpiWidth, kpiTop + kpiHeight)
            canvas.drawRoundRect(rect, 22f, 22f, cardBgPaint)
            canvas.drawRoundRect(rect, 22f, 22f, cardStrokePaint)
            canvas.drawText(label, left + 22f, kpiTop + 36f, kpiLabelPaint)
            canvas.drawText(value, left + 22f, kpiTop + 88f, kpiValuePaint)
            canvas.drawText(sub, left + 22f, kpiTop + 118f, kpiSubPaint)
        }

        val chartTop = 532f
        val chartHeight = 204f
        val chartRect = RectF(pad, chartTop, CARD_WIDTH - pad, chartTop + chartHeight)
        canvas.drawRoundRect(chartRect, 24f, 24f, cardBgPaint)
        canvas.drawRoundRect(chartRect, 24f, 24f, cardStrokePaint)

        val sectionPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textPrimary
            textSize = 26f
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
        }
        canvas.drawText("LISTENING RHYTHM", pad + 26f, chartTop + 42f, sectionPaint)

        val buckets = summary.dailyActivity
        if (buckets.isNotEmpty()) {
            val maxSec = buckets.maxOf { it.seconds }.coerceAtLeast(1L)
            val barAreaLeft = pad + 26f
            val barAreaWidth = contentWidth - 52f
            val barBottom = chartTop + chartHeight - 42f
            val barMaxH = 92f
            val step = barAreaWidth / buckets.size
            val barW = (step * 0.56f).coerceIn(14f, 52f)
            val barGradPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                shader = LinearGradient(
                    0f,
                    barBottom - barMaxH,
                    0f,
                    barBottom,
                    intArrayOf(secondary, accent),
                    null,
                    Shader.TileMode.CLAMP
                )
            }
            val barEmptyPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = theme.stroke.toArgb()
            }
            val dayLabelPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
                color = textMuted
                textSize = 18f
                textAlign = Paint.Align.CENTER
            }
            val showEvery = if (buckets.size > 7) 2 else 1
            buckets.forEachIndexed { idx, bucket ->
                val cx = barAreaLeft + step * idx + step * 0.5f
                val frac = (bucket.seconds.toFloat() / maxSec.toFloat()).coerceIn(0f, 1f)
                val h = if (bucket.seconds > 0L) (frac * barMaxH).coerceAtLeast(12f) else 6f
                val r = RectF(cx - barW / 2f, barBottom - h, cx + barW / 2f, barBottom)
                canvas.drawRoundRect(r, 8f, 8f, if (bucket.seconds > 0L) barGradPaint else barEmptyPaint)
                if (idx % showEvery == 0 || idx == buckets.lastIndex) {
                    canvas.drawText(bucket.label, cx, barBottom + 24f, dayLabelPaint)
                }
            }
        }

        val listsTop = 762f
        val listsHeight = 478f
        val colGap = 22f
        val colW = (contentWidth - colGap) / 2f

        val artistCard = RectF(pad, listsTop, pad + colW, listsTop + listsHeight)
        val trackCard = RectF(pad + colW + colGap, listsTop, CARD_WIDTH - pad, listsTop + listsHeight)
        canvas.drawRoundRect(artistCard, 24f, 24f, cardBgPaint)
        canvas.drawRoundRect(artistCard, 24f, 24f, cardStrokePaint)
        canvas.drawRoundRect(trackCard, 24f, 24f, cardBgPaint)
        canvas.drawRoundRect(trackCard, 24f, 24f, cardStrokePaint)

        canvas.drawText("TOP ARTISTS", artistCard.left + 26f, listsTop + 46f, sectionPaint)
        canvas.drawText("TOP TRACKS", trackCard.left + 26f, listsTop + 46f, sectionPaint)

        val rankPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = accent
            textSize = 26f
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
        }
        val rowTitlePaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textPrimary
            textSize = 24f
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
        }
        val rowSubPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textSecondary
            textSize = 19f
        }

        summary.topArtists.take(5).forEachIndexed { idx, artist ->
            val y = listsTop + 102f + idx * 74f
            canvas.drawText("${idx + 1}", artistCard.left + 26f, y, rankPaint)
            val maxW = colW - 86f
            val name = TextUtils.ellipsize(artist.artist, rowTitlePaint, maxW, TextUtils.TruncateAt.END).toString()
            canvas.drawText(name, artistCard.left + 64f, y, rowTitlePaint)
            val meta = "${ListeningStatsEngine.formatListeningTime(artist.seconds)} · ${artist.plays} plays"
            canvas.drawText(meta, artistCard.left + 64f, y + 26f, rowSubPaint)
        }

        summary.topTracks.take(5).forEachIndexed { idx, track ->
            val y = listsTop + 102f + idx * 74f
            canvas.drawText("${idx + 1}", trackCard.left + 26f, y, rankPaint)
            val maxW = colW - 86f
            val title = TextUtils.ellipsize(track.title, rowTitlePaint, maxW, TextUtils.TruncateAt.END).toString()
            canvas.drawText(title, trackCard.left + 64f, y, rowTitlePaint)
            val sub = TextUtils.ellipsize(
                "${track.artist} · ${ListeningStatsEngine.formatListeningTime(track.seconds)}",
                rowSubPaint,
                maxW,
                TextUtils.TruncateAt.END
            ).toString()
            canvas.drawText(sub, trackCard.left + 64f, y + 26f, rowSubPaint)
        }

        val footerPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = textMuted
            textSize = 22f
            textAlign = Paint.Align.CENTER
        }
        canvas.drawText(
            "100% Local · Ad-Free · PulsePlay v${AppUpdater.cleanCurrentVersion()}",
            CARD_WIDTH / 2f,
            CARD_HEIGHT - 48f,
            footerPaint
        )

        return bmp
    }

    suspend fun renderAndShare(
        context: Context,
        summary: ListeningStatsSummary,
        theme: PulseThemeSpec
    ): Result<File> = withContext(Dispatchers.IO) {
        runCatching {
            val bitmap = renderBitmap(summary, theme)
            val sharedDir = File(context.cacheDir, "shared").apply { mkdirs() }
            val outFile = File(sharedDir, "pulseplay-wrapped-${summary.range.key}.png")
            FileOutputStream(outFile).use { stream ->
                bitmap.compress(Bitmap.CompressFormat.PNG, 100, stream)
                stream.flush()
            }
            bitmap.recycle()

            val uri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                outFile
            )
            val sendIntent = Intent(Intent.ACTION_SEND).apply {
                type = "image/png"
                putExtra(Intent.EXTRA_STREAM, uri)
                putExtra(
                    Intent.EXTRA_TEXT,
                    "My PulsePlay Wrapped (${summary.range.label}): ${ListeningStatsEngine.formatListeningTime(summary.totalSeconds)} across ${summary.totalPlays} plays"
                )
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            val chooser = Intent.createChooser(sendIntent, "Share Pulse Wrapped").apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(chooser)
            outFile
        }
    }
}
