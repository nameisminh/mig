package io.github.nameisminh.mig

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.app.DownloadManager
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.URLUtil
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.webkit.JavascriptInterface
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Toast
import com.google.zxing.integration.android.IntentIntegrator
import java.net.URLDecoder

/**
 * Pair once by scanning the island's QR code; after that the app opens straight into the
 * remote (touchpad, keys, media, shelf files) served by the computer.
 */
class MainActivity : Activity() {
    private var web: WebView? = null
    private var chooser: ValueCallback<Array<Uri>>? = null
    private var pendingDownload: (() -> Unit)? = null
    private var pageFailures = 0
    private var localPage = false
    private val networks by lazy { getSystemService(android.net.ConnectivityManager::class.java) }
    private val networkListener = object : android.net.ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: android.net.Network) {
            runOnUiThread {
                if (isDestroyed || isFinishing || web == null || !localPage || Discover.localNetwork(this@MainActivity)) return@runOnUiThread
                val saved = Pairing.url(this@MainActivity) ?: return@runOnUiThread
                if (Pairing.relay(saved) != null) connect(saved)
            }
        }
    }
    private var loadFailed = false
    /** Bumped by each connect / search, so a late answer from an older one is ignored. */
    @Volatile private var attempt = 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        adopt(intent)
        show()
        runCatching { networks?.registerDefaultNetworkCallback(networkListener) }
        if (packageName == "io.github.nameisminh.mig") Updater.check(this)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (adopt(intent)) show()
    }

    /** Opened from the island's QR code via the camera app: pair with that computer. */
    private fun adopt(i: Intent?): Boolean {
        val url = i?.dataString?.let(Pairing::parse) ?: return false
        Pairing.save(this, url)
        return true
    }

    private fun show() {
        val url = Pairing.url(this)
        if (url == null) pairScreen(null) else connect(url)
    }

    /**
     * Opening the app: a "Connecting" screen right away, then a quick check that the computer
     * answers (1.2 s at most). Loading an address that doesn't answer straight into the WebView
     * left a blank screen for 20 s or more (the WebView's own connect timeout) before the
     * search for the computer's new address even started.
     */
    private fun connect(url: String) {
        pageFailures = 0
        val key = Pairing.key(url) ?: return pairScreen(null)
        if (!Discover.localNetwork(this)) {
            if (Pairing.relay(url) == null) return unreachable()
            return reconnect(skipSaved = true)
        }
        waiting(getString(R.string.connecting), Pairing.host(url))
        // load the WebView engine while the computer is pinged (the first WebView costs a few hundred ms)
        android.os.Looper.myQueue().addIdleHandler { runCatching { android.webkit.WebSettings.getDefaultUserAgent(this) }; false }
        val token = ++attempt
        val lan = Pairing.lan(url)
        Thread {
            // the Wi-Fi first (fastest); else the search, which ends with the relay
            val up = lan != null && Discover.ping(Pairing.host(lan), key, 1200)
            runOnUiThread {
                if (isFinishing || token != attempt) return@runOnUiThread
                if (up) remote(lan!!) else reconnect(skipSaved = lan != null)
            }
        }.start()
    }

    /** The logo, a line, a spinner: shown while connecting or searching. */
    private fun waitingView(title: String, hint: String?): View {
        val box = column()
        box.addView(EyesLogo(this), LinearLayout.LayoutParams(dp(92), dp(54)).apply { gravity = Gravity.CENTER_HORIZONTAL })
        box.addView(Ui.text(this, title, 22f, bold = true).apply { gravity = Gravity.CENTER }, gap(26))
        if (hint != null) box.addView(Ui.text(this, hint, 14.5f, 0x99FFFFFF.toInt()).apply { gravity = Gravity.CENTER }, gap(10))
        box.addView(android.widget.ProgressBar(this).apply { indeterminateTintList = Ui.tint(Ui.ACCENT) },
            LinearLayout.LayoutParams(dp(36), dp(36)).apply { gravity = Gravity.CENTER_HORIZONTAL; topMargin = dp(26) })
        return scroll(box)
    }

    private fun waiting(title: String, hint: String?) {
        dropWeb()
        setContentView(waitingView(title, hint))
    }

    // ------------------------------------------------------------------ pairing

    private fun pairScreen(message: String?) {
        attempt++
        dropWeb()
        val box = column()
        box.addView(EyesLogo(this), LinearLayout.LayoutParams(dp(92), dp(54)).apply { gravity = Gravity.CENTER_HORIZONTAL })
        box.addView(Ui.text(this, getString(R.string.app_name), 40f, bold = true).apply { gravity = Gravity.CENTER }, gap(18))
        box.addView(Ui.text(this, getString(R.string.pair_title), 17f, 0x99FFFFFF.toInt()).apply { gravity = Gravity.CENTER }, gap(2))
        val steps = listOf(R.string.step1, R.string.step2, R.string.step3)
        for ((i, s) in steps.withIndex()) box.addView(Ui.step(this, i + 1, getString(s)), gap(if (i == 0) 30 else 8))
        box.addView(Ui.text(this, getString(R.string.same_wifi), 13f, 0x66FFFFFF).apply { gravity = Gravity.CENTER }, gap(12))
        if (message != null) {
            box.addView(Ui.text(this, message, 14.5f, Ui.WARN).apply {
                gravity = Gravity.CENTER
                setPadding(dp(14), dp(12), dp(14), dp(12))
                background = Ui.rounded(context, 0x1FFF9F0A, 16f, 0x40FF9F0A)
            }, gap(18))
        }
        box.addView(Ui.button(this, " " + getString(R.string.scan) + " ", true) { scan() }, gap(28))
        box.addView(Ui.button(this, getString(R.string.enter_addr), false) { typeAddress() }, gap(10))
        setContentView(scroll(box))
    }

    private fun scan() {
        IntentIntegrator(this)
            .setDesiredBarcodeFormats(IntentIntegrator.QR_CODE)
            .setPrompt(getString(R.string.scan_prompt))
            .setBeepEnabled(false)
            .setOrientationLocked(false)
            .setCaptureActivity(ScanActivity::class.java)
            // DecodeHintManager turns this extra into DecodeHintType.TRY_HARDER
            .addExtra("TRY_HARDER", true)
            .initiateScan()
    }

    private fun typeAddress() {
        val field = EditText(this).apply {
            hint = getString(R.string.addr_hint)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            setSingleLine()
        }
        AlertDialog.Builder(this)
            .setTitle(R.string.enter_addr)
            .setView(LinearLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(field, -1, -2) })
            .setPositiveButton(R.string.ok) { _, _ -> pairWith(field.text.toString()) }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    private fun pairWith(text: String) {
        val url = Pairing.parse(text)
        if (url == null) {
            pairScreen(getString(R.string.bad_qr))
        } else {
            Pairing.save(this, url)
            connect(url)
        }
    }

    @Deprecated("Activity result API needs AndroidX; this app stays framework-only")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == PICK) {
            // not FileChooserParams.parseResult: it reads only data.data, but a picker allowed
            // to pick several files returns them in clipData (data.data null), so the page got
            // nothing and never sent anything
            val clip = data?.clipData
            val picked = when {
                resultCode != RESULT_OK || data == null -> null
                clip != null && clip.itemCount > 0 -> Array(clip.itemCount) { clip.getItemAt(it).uri }
                data.data != null -> arrayOf(data.data!!)
                else -> null
            }
            chooser?.onReceiveValue(picked)
            chooser = null
            return
        }
        val r = IntentIntegrator.parseActivityResult(requestCode, resultCode, data)
        if (r != null) {
            r.contents?.let(::pairWith)
            return
        }
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
    }

    // ------------------------------------------------------------------ remote

    @SuppressLint("SetJavaScriptEnabled")
    private fun remote(url: String) {
        dropWeb()
        localPage = !Pairing.isRelay(url)
        loadFailed = false
        val token = ++attempt
        val w = WebView(this).apply {
            setBackgroundColor(Ui.BG)
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            // the page is laid out in its own sizes: the phone's font size must not break it
            settings.textZoom = 100
            settings.mediaPlaybackRequiresUserGesture = false
            overScrollMode = View.OVER_SCROLL_NEVER
            // the page's own header shows a "Scan again" chip when this is there
            addJavascriptInterface(Bridge(), "MigApp")
            // the page hides its "get the app" link when it sees this
            settings.userAgentString = settings.userAgentString + " migApp/" + BuildConfigVersion
            webViewClient = object : WebViewClient() {
                override fun onReceivedError(view: WebView, req: WebResourceRequest, err: WebResourceError) {
                    if (req.isForMainFrame) failed(view, 0)
                }

                override fun onReceivedHttpError(view: WebView, req: WebResourceRequest, res: WebResourceResponse) {
                    if (req.isForMainFrame && res.statusCode >= 400) failed(view, res.statusCode)
                }

                private fun failed(view: WebView, status: Int) {
                    if (token != attempt || loadFailed) return
                    loadFailed = true
                    view.post {
                        if (token != attempt || web !== view || isFinishing || isDestroyed) return@post
                        when {
                            status == 403 -> pairScreen(getString(R.string.key_changed))
                            ++pageFailures > 3 -> unreachable()
                            else -> reconnect(skipSaved = true)
                        }
                    }
                }

                override fun onPageStarted(view: WebView, u: String, icon: android.graphics.Bitmap?) {
                    if (token == attempt) loadFailed = false
                }

                override fun onPageCommitVisible(view: WebView, u: String) {
                    if (token == attempt && !loadFailed) uncover(view)
                }

                override fun onPageFinished(view: WebView, u: String) {
                    if (token == attempt && !loadFailed) {
                        pageFailures = 0
                        uncover(view)
                    }
                }

                override fun shouldOverrideUrlLoading(view: WebView, req: WebResourceRequest): Boolean {
                    val same = req.url.host == Uri.parse(url).host && req.url.port == Uri.parse(url).port
                    if (!same) runCatching { startActivity(Intent(Intent.ACTION_VIEW, req.url)) }
                    return !same
                }
            }
            webChromeClient = object : WebChromeClient() {
                override fun onShowFileChooser(
                    view: WebView, callback: ValueCallback<Array<Uri>>, params: FileChooserParams,
                ): Boolean {
                    chooser?.onReceiveValue(null)
                    chooser = callback
                    val pick = params.createIntent().putExtra(
                        Intent.EXTRA_ALLOW_MULTIPLE, params.mode == FileChooserParams.MODE_OPEN_MULTIPLE
                    )
                    return try {
                        @Suppress("DEPRECATION")
                        startActivityForResult(pick, PICK)
                        true
                    } catch (e: Exception) {
                        chooser = null
                        false
                    }
                }
            }
            setDownloadListener { link, _, disposition, mime, _ -> download(link, disposition, mime) }
            loadUrl(url)
        }
        web = w
        // the connecting screen stays on top until the page has drawn (no blank screen meanwhile)
        val frame = android.widget.FrameLayout(this)
        frame.addView(w, -1, -1)
        val cover = waitingView(getString(R.string.connecting), Pairing.host(url))
        frame.addView(cover, -1, -1)
        cover.tag = COVER
        cover.postDelayed({
            if (token == attempt && web === w && cover.tag == COVER && !isFinishing && !isDestroyed) {
                if (++pageFailures > 3) unreachable() else reconnect(skipSaved = true)
            }
        }, 35_000)
        setContentView(frame)
    }

    /** The page has drawn: fade the connecting screen away. */
    private fun uncover(view: WebView) {
        val frame = view.parent as? ViewGroup ?: return
        val cover = frame.findViewWithTag<View>(COVER) ?: return
        cover.tag = null
        cover.animate().alpha(0f).setDuration(180).withEndAction { frame.removeView(cover) }.start()
    }

    /** What the remote page may ask of the app (only the page of the paired computer loads here). */
    private inner class Bridge {
        @JavascriptInterface
        fun rescan() = runOnUiThread { scan() }

        @JavascriptInterface
        fun host(): String = Pairing.url(this@MainActivity)?.let(Pairing::host) ?: ""

        /** The computer's clipboard, copied on the phone (the page's "Copy" button). */
        @JavascriptInterface
        fun copy(text: String) = runOnUiThread {
            val cm = getSystemService(CLIPBOARD_SERVICE) as android.content.ClipboardManager
            cm.setPrimaryClip(android.content.ClipData.newPlainText("mig", text))
        }
    }

    /** The page did not load: the computer may have a new address on the Wi-Fi, so look for it. */
    private fun reconnect(skipSaved: Boolean = false) {
        val saved = Pairing.url(this) ?: return pairScreen(null)
        val internet = !Discover.localNetwork(this) && Pairing.relay(saved) != null
        waiting(getString(R.string.finding), getString(if (internet) R.string.relay_wait else R.string.finding_hint))
        val token = ++attempt
        Thread {
            val found = Discover.find(this, saved, checkSaved = !skipSaved) { token != attempt }
            runOnUiThread {
                if (isFinishing || token != attempt) return@runOnUiThread
                if (found == null) {
                    unreachable()
                } else {
                    val merged = Pairing.merge(saved, found)
                    if (merged != saved) {
                        Pairing.save(this, merged)
                        Toast.makeText(this, getString(R.string.found_again, Pairing.host(found)), Toast.LENGTH_SHORT).show()
                    } else if (Pairing.isRelay(found)) {
                        Toast.makeText(this, R.string.via_internet, Toast.LENGTH_SHORT).show()
                    }
                    remote(found)
                }
            }
        }.start()
    }

    private fun unreachable() {
        dropWeb()
        val box = column()
        box.addView(EyesLogo(this, asleep = true), LinearLayout.LayoutParams(dp(92), dp(54)).apply { gravity = Gravity.CENTER_HORIZONTAL })
        box.addView(Ui.text(this, getString(R.string.cant_reach), 24f, bold = true).apply { gravity = Gravity.CENTER }, gap(26))
        val hint = when {
            Discover.localNetwork(this) -> R.string.cant_reach_hint
            Pairing.url(this)?.let(Pairing::relay) == null -> R.string.need_relay
            else -> R.string.relay_failed
        }
        box.addView(Ui.text(this, getString(hint), 15f, 0x99FFFFFF.toInt()).apply { gravity = Gravity.CENTER }, gap(10))
        Pairing.url(this)?.let { u ->
            box.addView(Ui.text(this, Pairing.host(u), 13f, 0x55FFFFFF).apply { gravity = Gravity.CENTER }, gap(10))
        }
        box.addView(Ui.button(this, getString(R.string.retry), true) { Pairing.url(this)?.let(::connect) ?: pairScreen(null) }, gap(36))
        box.addView(Ui.button(this, getString(R.string.rescan), false) { scan() }, gap(10))
        setContentView(scroll(box))
    }

    private fun dropWeb() {
        web?.let {
            it.stopLoading()
            (it.parent as? ViewGroup)?.removeView(it)
            it.destroy()
        }
        web = null
    }

    /** Shelf files go to the phone's Download folder through the system download manager. */
    private fun download(link: String, disposition: String?, mime: String?) {
        val name = utf8Name(disposition) ?: URLUtil.guessFileName(link, disposition, mime)
        val go = {
            val req = DownloadManager.Request(Uri.parse(link))
                .setTitle(name)
                .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
                .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name)
            (getSystemService(DOWNLOAD_SERVICE) as DownloadManager).enqueue(req)
            Toast.makeText(this, getString(R.string.downloading, name), Toast.LENGTH_SHORT).show()
        }
        if (Build.VERSION.SDK_INT < 29 &&
            checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED
        ) {
            pendingDownload = go
            requestPermissions(arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), STORAGE)
        } else {
            go()
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, results: IntArray) {
        if (requestCode == STORAGE) {
            if (results.firstOrNull() == PackageManager.PERMISSION_GRANTED) pendingDownload?.invoke()
            else Toast.makeText(this, R.string.need_storage, Toast.LENGTH_LONG).show()
            pendingDownload = null
        }
    }

    /** filename*=UTF-8''… (Vietnamese names); the plain filename= has them as "_". */
    private fun utf8Name(disposition: String?): String? {
        val m = Regex("""filename\*=UTF-8''([^;]+)""", RegexOption.IGNORE_CASE).find(disposition ?: return null)
            ?: return null
        return runCatching { URLDecoder.decode(m.groupValues[1].replace("+", "%2B"), "UTF-8") }.getOrNull()
            ?.replace(Regex("""[\\/:*?"<>|]"""), "_")?.takeIf { it.isNotBlank() }
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        val w = web
        if (w == null) {
            @Suppress("DEPRECATION") super.onBackPressed()
            return
        }
        // the page first: an open video closes, another tab goes back to the touchpad
        w.evaluateJavascript("window.migBack?migBack():false") { handled ->
            if (handled == "true") return@evaluateJavascript
            if (w.canGoBack()) w.goBack() else @Suppress("DEPRECATION") super.onBackPressed()
        }
    }

    override fun onResume() {
        super.onResume()
        web?.onResume()
    }

    override fun onPause() {
        web?.onPause()
        super.onPause()
    }

    override fun onDestroy() {
        attempt++
        runCatching { networks?.unregisterNetworkCallback(networkListener) }
        dropWeb()
        super.onDestroy()
    }

    // ------------------------------------------------------------------ small views

    private fun column() = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(24), dp(40), dp(24), dp(32))
    }

    /** A screen that scrolls on short phones, centered on tall ones, over the glow background. */
    private fun scroll(content: LinearLayout) = ScrollView(this).apply {
        isFillViewport = true
        background = Ui.screen(context)
        addView(content, ViewGroup.LayoutParams(-1, -1))
        content.alpha = 0f
        content.translationY = dp(12).toFloat()
        content.animate().alpha(1f).translationY(0f).setDuration(280).start()
    }

    private fun gap(top: Int) = LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(top) }

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()

    private val BuildConfigVersion: String
        get() = runCatching { packageManager.getPackageInfo(packageName, 0).versionName }.getOrNull() ?: "?"

    private companion object {
        const val PICK = 7101
        const val STORAGE = 7102
        const val COVER = "cover"
    }
}
