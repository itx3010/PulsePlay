package com.pulseplay.android.data.updater

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import com.pulseplay.android.BuildConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.io.FileOutputStream
import java.net.URI
import java.security.MessageDigest
import java.util.Locale
import java.util.concurrent.TimeUnit

data class SemVer(
    val major: Long,
    val minor: Long,
    val patch: Long,
    val preRelease: String? = null
) : Comparable<SemVer> {

    override fun compareTo(other: SemVer): Int {
        val majorCmp = major.compareTo(other.major)
        if (majorCmp != 0) return majorCmp
        val minorCmp = minor.compareTo(other.minor)
        if (minorCmp != 0) return minorCmp
        val patchCmp = patch.compareTo(other.patch)
        if (patchCmp != 0) return patchCmp
        return when {
            preRelease == null && other.preRelease == null -> 0
            preRelease == null && other.preRelease != null -> 1
            preRelease != null && other.preRelease == null -> -1
            else -> preRelease!!.compareTo(other.preRelease!!)
        }
    }

    companion object {
        fun parse(raw: String): SemVer? {
            val trimmed = raw.trim()
            val stripped = when {
                trimmed.startsWith("v") || trimmed.startsWith("V") -> trimmed.substring(1)
                else -> trimmed
            }
            if (stripped.isEmpty() || stripped.length > 64) return null
            val withoutBuild = stripped.substringBefore("+")
            val dashIdx = withoutBuild.indexOf('-')
            val core: String
            val pre: String?
            if (dashIdx >= 0) {
                core = withoutBuild.substring(0, dashIdx)
                val rawPre = withoutBuild.substring(dashIdx + 1)
                if (rawPre.isEmpty()) return null
                pre = rawPre.lowercase(Locale.US)
            } else {
                core = withoutBuild
                pre = null
            }
            val parts = core.split('.')
            if (parts.size != 3) return null
            val major = parts[0].toLongOrNull()?.takeIf { it >= 0L } ?: return null
            val minor = parts[1].toLongOrNull()?.takeIf { it >= 0L } ?: return null
            val patch = parts[2].toLongOrNull()?.takeIf { it >= 0L } ?: return null
            return SemVer(major, minor, patch, pre)
        }
    }
}

data class ParsedApkRelease(
    val version: String,
    val releaseUrl: String,
    val releaseNotes: String,
    val assetName: String,
    val assetUrl: String,
    val assetSizeBytes: Long,
    val sha256: String?,
    val checksumAssetUrl: String?
)

enum class UpdateCheckStatus {
    IDLE,
    CHECKING,
    UP_TO_DATE,
    AVAILABLE,
    DOWNLOADING,
    READY_TO_INSTALL,
    NEEDS_INSTALL_PERMISSION,
    ERROR
}

enum class InstallLaunchOutcome {
    LAUNCHED,
    NEEDS_PERMISSION,
    FAILED
}

data class UpdateUiState(
    val currentVersion: String = AppUpdater.cleanCurrentVersion(),
    val status: UpdateCheckStatus = UpdateCheckStatus.IDLE,
    val latestVersion: String? = null,
    val releaseUrl: String? = null,
    val releaseNotes: String = "",
    val assetSizeBytes: Long = 0L,
    val downloadedBytes: Long = 0L,
    val downloadedApkPath: String? = null,
    val errorMessage: String? = null,
    val dismissedBannerVersion: String? = null,
    val dismissedDialogVersion: String? = null,
    val forceShowDialog: Boolean = false
) {
    val hasActiveUpdate: Boolean
        get() {
            val activeStatus = status == UpdateCheckStatus.AVAILABLE ||
                status == UpdateCheckStatus.DOWNLOADING ||
                status == UpdateCheckStatus.READY_TO_INSTALL ||
                status == UpdateCheckStatus.NEEDS_INSTALL_PERMISSION
            return activeStatus && !latestVersion.isNullOrBlank()
        }

    val shouldShowDialog: Boolean
        get() {
            if (!hasActiveUpdate) return false
            if (forceShowDialog) return true
            val ver = latestVersion ?: return false
            return dismissedDialogVersion != ver
        }

    val shouldShowBanner: Boolean
        get() {
            if (!hasActiveUpdate) return false
            val ver = latestVersion ?: return false
            return dismissedBannerVersion != ver
        }

    val downloadProgress: Float
        get() = if (assetSizeBytes > 0L) {
            (downloadedBytes.toFloat() / assetSizeBytes.toFloat()).coerceIn(0f, 1f)
        } else {
            0f
        }
}

class AppUpdater(
    private val context: Context,
    private val httpClient: OkHttpClient
) {
    private val downloadClient: OkHttpClient = httpClient.newBuilder()
        .connectTimeout(20, TimeUnit.SECONDS)
        .readTimeout(90, TimeUnit.SECONDS)
        .followRedirects(true)
        .followSslRedirects(true)
        .build()

    companion object {
        const val LATEST_RELEASE_URL = "https://api.github.com/repos/itx3010/PulsePlay/releases/latest"
        const val TARGET_ASSET_NAME = "PulsePlay-Android.apk"
        const val MAX_APK_BYTES = 200L * 1024L * 1024L
        const val MIN_APK_BYTES = 1024L * 1024L
        const val MAX_CHECKSUM_BYTES = 256 * 1024

        private val ALLOWED_HOSTS = setOf(
            "github.com",
            "api.github.com",
            "objects.githubusercontent.com",
            "release-assets.githubusercontent.com",
            "uploads.github.com"
        )

        private val json = Json { ignoreUnknownKeys = true }
        private val TOKEN_DELIMITERS = charArrayOf(' ', '\t', '`', '*', ':', '=', '(', ')', '|', ',', ';')
        private val BULLET_PREFIX_REGEX = Regex("""^[-*•+]+\s+""")
        private val MARKDOWN_BOLD_REGEX = Regex("""\*\*([^*]+)\*\*""")
        private val MARKDOWN_CODE_REGEX = Regex("""`([^`]+)`""")
        private val MARKDOWN_LINK_REGEX = Regex("""\[([^\]]+)]\([^)]+\)""")
        private val HEX_HASH_LINE_REGEX = Regex("""^[0-9a-fA-F]{40,}\s+.*""")

        fun parseReleaseNotesHighlights(notes: String, maxItems: Int = 8): List<String> {
            val limit = maxItems.coerceAtLeast(1)
            val highlights = mutableListOf<String>()
            for (rawLine in notes.replace("\r\n", "\n").lineSequence()) {
                val trimmed = rawLine.trim()
                if (trimmed.isEmpty()) continue
                if (trimmed.startsWith("#") || trimmed.startsWith("```") || trimmed.startsWith("|")) continue
                if (HEX_HASH_LINE_REGEX.matches(trimmed)) continue
                val cleaned = trimmed
                    .replace(BULLET_PREFIX_REGEX, "")
                    .replace(MARKDOWN_BOLD_REGEX, "$1")
                    .replace(MARKDOWN_CODE_REGEX, "$1")
                    .replace(MARKDOWN_LINK_REGEX, "$1")
                    .trim()
                if (cleaned.length < 4) continue
                highlights.add(cleaned)
                if (highlights.size >= limit) break
            }
            if (highlights.isEmpty()) {
                highlights.add("Includes reliability fixes, audio improvements, and polish.")
            }
            return highlights
        }

        fun cleanCurrentVersion(rawVersion: String = BuildConfig.VERSION_NAME): String {
            return sanitizeVersionFilename(rawVersion.substringBefore("-")) ?: "1.2.8"
        }

        fun isNewerVersion(current: String, candidate: String): Boolean {
            val cur = SemVer.parse(current) ?: return false
            val cand = SemVer.parse(candidate) ?: return false
            return cand > cur
        }

        fun sanitizeVersionFilename(version: String): String? {
            val parsed = SemVer.parse(version) ?: return null
            val base = "${parsed.major}.${parsed.minor}.${parsed.patch}"
            val pre = parsed.preRelease ?: return base
            val clean = pre.filter { it.isLetterOrDigit() || it == '.' || it == '-' }.take(24)
            return if (clean.isEmpty()) base else "$base-$clean"
        }

        fun isValidSha256Hex(raw: String): Boolean {
            if (raw.length != 64) return false
            return raw.all { ch ->
                ch in '0'..'9' || ch in 'a'..'f' || ch in 'A'..'F'
            }
        }

        fun isAllowedUpdateUrl(raw: String): Boolean {
            val trimmed = raw.trim()
            if (trimmed.isEmpty()) return false
            val uri = runCatching { URI(trimmed) }.getOrNull() ?: return false
            if (!"https".equals(uri.scheme, ignoreCase = true)) return false
            val host = uri.host?.lowercase(Locale.US) ?: return false
            return host in ALLOWED_HOSTS
        }

        fun parseDigestSha256(digest: String): String? {
            val trimmed = digest.trim()
            val hex = when {
                trimmed.startsWith("sha256:", ignoreCase = true) -> trimmed.substring(7).trim()
                else -> trimmed
            }
            return if (isValidSha256Hex(hex)) hex.lowercase(Locale.US) else null
        }

        fun extractSha256ForAsset(text: String, assetName: String = TARGET_ASSET_NAME): String? {
            val needle = assetName.lowercase(Locale.US)
            for (line in text.lineSequence()) {
                val trimmed = line.trim()
                if (trimmed.isEmpty()) continue
                if (!trimmed.lowercase(Locale.US).contains(needle)) continue
                for (token in trimmed.split(*TOKEN_DELIMITERS)) {
                    val hex = parseDigestSha256(token)
                    if (hex != null) return hex
                }
            }
            val tokens = text.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
            if (tokens.size == 1) {
                parseDigestSha256(tokens[0])?.let { return it }
            }
            return null
        }

        fun isChecksumAssetName(name: String): Boolean {
            val lower = name.trim().lowercase(Locale.US)
            return lower == "pulseplay-android.apk.sha256" ||
                lower == "sha256sums.txt" ||
                lower == "sha256sums" ||
                lower == "checksums.txt" ||
                lower == "checksums.sha256" ||
                (lower.contains("sha256") && lower.endsWith(".txt"))
        }

        fun hasValidApkZipHeader(bytes: ByteArray): Boolean {
            return bytes.size >= 4 &&
                bytes[0] == 0x50.toByte() &&
                bytes[1] == 0x4B.toByte() &&
                bytes[2] == 0x03.toByte() &&
                bytes[3] == 0x04.toByte()
        }

        fun parseLatestReleaseJson(jsonBody: String): Result<ParsedApkRelease> = runCatching {
            val root = json.parseToJsonElement(jsonBody).jsonObject
            val draft = root["draft"]?.jsonPrimitive?.booleanOrNull ?: false
            val prerelease = root["prerelease"]?.jsonPrimitive?.booleanOrNull ?: false
            if (draft || prerelease) {
                throw IllegalStateException("Latest release is a draft or prerelease.")
            }

            val tagName = root["tag_name"]?.jsonPrimitive?.contentOrNull.orEmpty()
            val cleanVersion = sanitizeVersionFilename(tagName)
                ?: throw IllegalStateException("Invalid release tag: $tagName")

            val assets = (root["assets"] as? JsonArray).orEmpty()
                .mapNotNull { it as? JsonObject }

            val apkAsset = assets.firstOrNull { asset ->
                asset["name"]?.jsonPrimitive?.contentOrNull.equals(TARGET_ASSET_NAME, ignoreCase = true)
            } ?: throw IllegalStateException("Release $cleanVersion has no $TARGET_ASSET_NAME asset.")

            val assetName = apkAsset["name"]?.jsonPrimitive?.contentOrNull.orEmpty()
            val assetUrl = apkAsset["browser_download_url"]?.jsonPrimitive?.contentOrNull.orEmpty()
            if (!isAllowedUpdateUrl(assetUrl)) {
                throw IllegalStateException("Release asset URL is not an allow-listed GitHub HTTPS host.")
            }
            val assetSize = apkAsset["size"]?.jsonPrimitive?.longOrNull ?: 0L

            val rawReleaseUrl = root["html_url"]?.jsonPrimitive?.contentOrNull.orEmpty()
            val releaseUrl = if (isAllowedUpdateUrl(rawReleaseUrl)) {
                rawReleaseUrl
            } else {
                "https://github.com/itx3010/PulsePlay/releases/tag/v$cleanVersion"
            }

            val body = root["body"]?.jsonPrimitive?.contentOrNull.orEmpty()
            val directDigest = apkAsset["digest"]?.jsonPrimitive?.contentOrNull?.let(::parseDigestSha256)
            val sha256 = directDigest ?: extractSha256ForAsset(body, assetName)

            val checksumAssetUrl = assets.firstOrNull { asset ->
                isChecksumAssetName(asset["name"]?.jsonPrimitive?.contentOrNull.orEmpty())
            }?.get("browser_download_url")?.jsonPrimitive?.contentOrNull?.takeIf(::isAllowedUpdateUrl)

            ParsedApkRelease(
                version = cleanVersion,
                releaseUrl = releaseUrl,
                releaseNotes = body.trim().take(1200),
                assetName = assetName,
                assetUrl = assetUrl,
                assetSizeBytes = assetSize.coerceAtLeast(0L),
                sha256 = sha256,
                checksumAssetUrl = checksumAssetUrl
            )
        }

        private fun bytesToHex(bytes: ByteArray): String {
            val sb = StringBuilder(bytes.size * 2)
            for (b in bytes) {
                sb.append(String.format(Locale.US, "%02x", b))
            }
            return sb.toString()
        }
    }

    suspend fun fetchLatestRelease(currentVersion: String = cleanCurrentVersion()): Result<ParsedApkRelease?> =
        withContext(Dispatchers.IO) {
            runCatching {
                val request = Request.Builder()
                    .url(LATEST_RELEASE_URL)
                    .header("Accept", "application/vnd.github+json")
                    .header("User-Agent", "PulsePlay-Android/$currentVersion")
                    .build()

                val body = httpClient.newCall(request).execute().use { resp ->
                    if (!resp.isSuccessful) {
                        throw IllegalStateException("GitHub API returned HTTP ${resp.code}.")
                    }
                    resp.body?.string().orEmpty()
                }

                val candidate = parseLatestReleaseJson(body).getOrThrow()
                if (!isNewerVersion(currentVersion, candidate.version)) {
                    return@runCatching null
                }

                if (candidate.sha256 == null && candidate.checksumAssetUrl != null) {
                    val checksumText = fetchChecksumText(candidate.checksumAssetUrl, currentVersion)
                    val resolvedHash = checksumText?.let { extractSha256ForAsset(it, candidate.assetName) }
                    candidate.copy(sha256 = resolvedHash)
                } else {
                    candidate
                }
            }
        }

    private fun fetchChecksumText(url: String, currentVersion: String): String? {
        if (!isAllowedUpdateUrl(url)) return null
        val req = Request.Builder()
            .url(url)
            .header("User-Agent", "PulsePlay-Android/$currentVersion")
            .build()
        return runCatching {
            httpClient.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return@use null
                if (!isAllowedUpdateUrl(resp.request.url.toString())) return@use null
                val stream = resp.body?.byteStream() ?: return@use null
                val buffer = ByteArray(MAX_CHECKSUM_BYTES)
                var total = 0
                while (total < buffer.size) {
                    val read = stream.read(buffer, total, buffer.size - total)
                    if (read <= 0) break
                    total += read
                }
                String(buffer, 0, total, Charsets.UTF_8)
            }
        }.getOrNull()
    }

    suspend fun downloadVerifiedApk(
        candidate: ParsedApkRelease,
        minBytes: Long = MIN_APK_BYTES,
        onProgress: (downloaded: Long, total: Long) -> Unit
    ): Result<File> = withContext(Dispatchers.IO) {
        runCatching {
            if (!isAllowedUpdateUrl(candidate.assetUrl)) {
                throw IllegalStateException("Blocked update URL outside allow-listed GitHub hosts.")
            }
            val expectedHash = candidate.sha256?.takeIf(::isValidSha256Hex)
                ?: throw IllegalStateException("Missing SHA-256 checksum for ${candidate.assetName}.")

            val updatesDir = File(context.cacheDir, "updates").apply { mkdirs() }
            val safeVer = sanitizeVersionFilename(candidate.version)
                ?: throw IllegalStateException("Invalid update version.")
            val targetFile = File(updatesDir, "PulsePlay-$safeVer.apk")
            val partFile = File(updatesDir, "PulsePlay-$safeVer.apk.part")

            if (targetFile.exists() && targetFile.length() >= minBytes) {
                val existingHash = computeFileSha256(targetFile)
                if (existingHash.equals(expectedHash, ignoreCase = true) && fileHasApkZipHeader(targetFile)) {
                    onProgress(targetFile.length(), targetFile.length())
                    return@runCatching targetFile
                }
                targetFile.delete()
            }

            partFile.delete()
            val request = Request.Builder()
                .url(candidate.assetUrl)
                .header("User-Agent", "PulsePlay-Android/${cleanCurrentVersion()}")
                .build()

            downloadClient.newCall(request).execute().use { resp ->
                if (!resp.isSuccessful) {
                    throw IllegalStateException("APK download failed with HTTP ${resp.code}.")
                }
                if (!isAllowedUpdateUrl(resp.request.url.toString())) {
                    throw IllegalStateException("Redirected update download left allow-listed GitHub hosts.")
                }
                val body = resp.body ?: throw IllegalStateException("Empty APK response body.")
                val declaredLength = body.contentLength().takeIf { it > 0L } ?: candidate.assetSizeBytes
                if (declaredLength > MAX_APK_BYTES) {
                    throw IllegalStateException("APK exceeds maximum allowed size.")
                }

                val digest = MessageDigest.getInstance("SHA-256")
                val headerBytes = ByteArray(4)
                var headerRead = 0
                var downloaded = 0L
                var lastReported = 0L

                body.byteStream().use { input ->
                    FileOutputStream(partFile).use { output ->
                        val chunk = ByteArray(32 * 1024)
                        while (true) {
                            val n = input.read(chunk)
                            if (n < 0) break
                            if (n == 0) continue
                            downloaded += n
                            if (downloaded > MAX_APK_BYTES) {
                                throw IllegalStateException("APK download exceeded size limit.")
                            }
                            if (headerRead < 4) {
                                val toCopy = minOf(4 - headerRead, n)
                                System.arraycopy(chunk, 0, headerBytes, headerRead, toCopy)
                                headerRead += toCopy
                            }
                            digest.update(chunk, 0, n)
                            output.write(chunk, 0, n)
                            if (downloaded - lastReported >= 64 * 1024L || downloaded == declaredLength) {
                                lastReported = downloaded
                                onProgress(downloaded, declaredLength)
                            }
                        }
                        output.flush()
                    }
                }

                if (downloaded < minBytes) {
                    partFile.delete()
                    throw IllegalStateException("Downloaded APK is unexpectedly small.")
                }
                if (headerRead < 4 || !hasValidApkZipHeader(headerBytes)) {
                    partFile.delete()
                    throw IllegalStateException("Downloaded file is not a valid APK archive.")
                }

                val actualHash = bytesToHex(digest.digest())
                if (!actualHash.equals(expectedHash, ignoreCase = true)) {
                    partFile.delete()
                    throw IllegalStateException("SHA-256 checksum verification failed for update APK.")
                }
            }

            updatesDir.listFiles()?.forEach { existing ->
                if (existing.name.endsWith(".apk") && existing.name != targetFile.name) {
                    existing.delete()
                }
            }

            if (targetFile.exists()) targetFile.delete()
            if (!partFile.renameTo(targetFile)) {
                partFile.copyTo(targetFile, overwrite = true)
                partFile.delete()
            }
            targetFile
        }
    }

    fun launchApkInstaller(apkFile: File): InstallLaunchOutcome {
        if (!apkFile.exists()) return InstallLaunchOutcome.FAILED
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !context.packageManager.canRequestPackageInstalls()) {
            return InstallLaunchOutcome.NEEDS_PERMISSION
        }
        return runCatching {
            val uri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                apkFile
            )
            val intent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            context.startActivity(intent)
            InstallLaunchOutcome.LAUNCHED
        }.getOrElse { InstallLaunchOutcome.FAILED }
    }

    fun openInstallPermissionSettings(): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return false
        return runCatching {
            val intent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${context.packageName}")
            ).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(intent)
            true
        }.getOrDefault(false)
    }

    private fun computeFileSha256(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buf = ByteArray(32 * 1024)
            while (true) {
                val n = input.read(buf)
                if (n <= 0) break
                digest.update(buf, 0, n)
            }
        }
        return bytesToHex(digest.digest())
    }

    private fun fileHasApkZipHeader(file: File): Boolean {
        val header = ByteArray(4)
        val read = file.inputStream().use { it.read(header) }
        return read == 4 && hasValidApkZipHeader(header)
    }
}
