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
    private var pairedNetwork: android.net.Network? = null
    private var home: Home? = null
    @Volatile private var listing = 0
    private val networkListener = object : android.net.ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: android.net.Network) {
            runOnUiThread {
                if (isDestroyed || isFinishing) return@runOnUiThread
                if (home != null && network != pairedNetwork) {
                    show()
                    return@runOnUiThread
                }
                if (web == null || !localPage || Discover.localNetwork(this@MainActivity)) return@runOnUiThread
                val saved = Pairing.url(this@MainActivity) ?: return@runOnUiThread
                if (Pairing.relay(saved) != null) connect(saved)
            }
        }
    }
    private var loadFailed = false
    private var sheet: Sheet? = null
    /** Bumped by each connect / search, so a late answer from an older one is ignored. */
    @Volatile private var attempt = 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        show()
        // not again when Android brings the app back: the address may be an old one by now
        if (savedInstanceState == null && intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0) {
            adopt(intent)
            shortcut(intent)
        }
        runCatching { networks?.registerDefaultNetworkCallback(networkListener) }
        if (packageName == "io.github.nameisminh.mig") Updater.check(this)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        adopt(intent)
        shortcut(intent)
    }

    /** Long press on the app icon: straight to sending, receiving or the remote. */
    private fun shortcut(i: Intent?) {
        if (Pairing.url(this) == null) return
        when (i?.action) {
            "send" -> pickFiles()
            "receive" -> receiveFiles()
            "remote" -> control()
        }
    }

    private fun addShortcuts() {
        if (Build.VERSION.SDK_INT < 25) return
        fun one(id: String, label: Int, icon: Int, color: Int): android.content.pm.ShortcutInfo {
            val size = dp(48)
            val pic = android.graphics.Bitmap.createBitmap(size, size, android.graphics.Bitmap.Config.ARGB_8888)
            val c = android.graphics.Canvas(pic)
            c.drawCircle(size / 2f, size / 2f, size / 2f, android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { this.color = color })
            getDrawable(icon)?.apply { setBounds(size / 4, size / 4, size * 3 / 4, size * 3 / 4); draw(c) }
            return android.content.pm.ShortcutInfo.Builder(this, id)
                .setShortLabel(getString(label))
                .setIcon(android.graphics.drawable.Icon.createWithBitmap(pic))
                .setIntent(Intent(this, MainActivity::class.java).setAction(id))
                .build()
        }
        runCatching {
            getSystemService(android.content.pm.ShortcutManager::class.java).dynamicShortcuts = listOf(
                one("send", R.string.send_file, R.drawable.ic_send, 0xFF0A84FF.toInt()),
                one("receive", R.string.receive_file, R.drawable.ic_receive, 0xFF1FA64A.toInt()),
                one("remote", R.string.open_remote, R.drawable.ic_remote, 0xFF5B5BD6.toInt()),
            )
        }
    }

    // File transfer is independent of the WebView and its control socket.
    private fun computer(saved: String) {
        val token = ++attempt
        dropWeb()
        pairedNetwork = networks?.activeNetwork
        addShortcuts()
        val screen = Home(this)
        home = screen
        screen.say(getString(R.string.finding), 0x66FFFFFF)
        setContentView(screen.view)
        if (resumed) screen.resume()
        val canRoute = Discover.localNetwork(this) || Pairing.relay(saved) != null
        if (!canRoute) {
            screen.say(getString(R.string.need_relay), Ui.WARN)
            return
        }
        Thread {
            val lan = Pairing.lan(saved)
            val relay = Pairing.relay(saved)
            val found = if (lan != null && Discover.localNetwork(this)) {
                Discover.findLan(this, saved) { token != attempt }
            } else null
            val local = found != null
            val result = when {
                local -> R.string.pc_local
                relay == null -> when {
                    !Discover.localNetwork(this) -> R.string.need_relay
                    lan != null && Discover.relayStatus(lan, 1500) == 403 -> R.string.key_changed
                    else -> R.string.cant_reach_hint
                }
                else -> when (Discover.relayStatus(relay, 8000)) {
                    200 -> R.string.via_internet
                    403 -> R.string.key_changed
                    502, 503, 504 -> R.string.pc_offline
                    else -> R.string.relay_failed
                }
            }
            runOnUiThread {
                if (token == attempt && !isDestroyed && !isFinishing) {
                    if (found != null && found != lan) Pairing.save(this, Pairing.merge(saved, found))
                    val way = found ?: relay.takeIf { result == R.string.via_internet }
                    screen.say(getString(result), if (way != null) Ui.OK else Ui.WARN)
                    if (way != null) screen.connected(way)
                }
            }
        }.start()
    }

    @Suppress("DEPRECATION")
    fun pickFiles() {
        val pick = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        }
        runCatching { startActivityForResult(pick, SEND_FILES) }
            .onFailure { Toast.makeText(this, R.string.send_failed, Toast.LENGTH_LONG).show() }
    }

    fun receiveFiles() {
        val saved = Pairing.url(this) ?: return
        val token = ++listing
        var base: String? = null
        sheet?.dismiss()
        val panel = Sheet(this) { files ->
            base?.let { b -> save(files.map { Pairing.endpoint(b, "/f/" + it.id) to safe(it.name) }) }
        }
        sheet = panel
        panel.setOnDismissListener { if (token == listing) listing++ }
        panel.show()
        Thread {
            val way = Discover.fileRoute(this, saved) { token != listing }
            val files = way?.let { runCatching { Upload.listFiles(it) } }
            runOnUiThread {
                if (token != listing || isFinishing || isDestroyed) return@runOnUiThread
                base = way
                val items = files?.getOrNull()
                when {
                    items == null -> panel.message(getString(when ((files?.exceptionOrNull() as? Upload.RouteError)?.code) {
                        403 -> R.string.key_changed
                        502, 503, 504 -> R.string.pc_offline
                        else -> R.string.cant_reach_hint
                    }))
                    items.isEmpty() -> panel.message(getString(R.string.shelf_empty))
                    else -> panel.files(items)
                }
            }
        }.start()
    }

    /**
     * Opened from the island's QR code via the camera app: pair with that computer. Any web page
     * can open such a link too, and the files and notifications sent later would go to its
     * computer, so another one than the one known has to be agreed to.
     */
    private fun adopt(i: Intent?) {
        val url = i?.dataString?.let(Pairing::parse) ?: return
        val known = Pairing.url(this)
        if (known != null && Pairing.key(known) == Pairing.key(url)) return pairWith(url)
        AlertDialog.Builder(this)
            .setTitle(R.string.pair_ask)
            .setMessage(getString(R.string.pair_ask_text, Pairing.host(url)))
            .setPositiveButton(R.string.pair_yes) { _, _ -> pairWith(url) }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    fun control() = Pairing.url(this)?.let(::connect) ?: pairScreen(null)

    fun show() {
        val url = Pairing.url(this)
        if (url == null) pairScreen(null) else computer(url)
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
            val base = Pairing.relay(url) ?: return unreachable()
            // Cellular can open the authenticated page directly, even if a ping timed out.
            return remote(base)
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

    fun scan() {
        if (!resumed || isFinishing) return
        android.app.AlertDialog.Builder(this)
            .setMessage(R.string.camera_notice)
            .setNegativeButton(android.R.string.cancel, null)
            .setPositiveButton(android.R.string.ok) { _, _ -> if (resumed) openScanner() }
            .show()
    }

    private fun openScanner() {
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
            computer(url)
        }
    }

    @Deprecated("Activity result API needs AndroidX; this app stays framework-only")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == SEND_FILES) {
            if (resultCode != RESULT_OK || data == null) return
            val clip = data.clipData
            val files = if (clip == null) listOfNotNull(data.data)
                else (0 until clip.itemCount).mapNotNull { clip.getItemAt(it).uri }
            if (files.isNotEmpty()) startActivity(Intent(this, ShareActivity::class.java).apply {
                action = Intent.ACTION_SEND_MULTIPLE
                putParcelableArrayListExtra(Intent.EXTRA_STREAM, ArrayList(files))
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            })
            return
        }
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
                    stopSync()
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
    private val clipboard by lazy { getSystemService(CLIPBOARD_SERVICE) as android.content.ClipboardManager }
    private var syncPage: WebView? = null
    private var syncUrl: String? = null
    private var initialCopy = false
    private var lastText: String? = null
    private var resumed = false
    private val clipListener = android.content.ClipboardManager.OnPrimaryClipChangedListener { sendCopy() }

    private fun stopSync() {
        if (syncPage != null) clipboard.removePrimaryClipChangedListener(clipListener)
        syncPage = null
        syncUrl = null
        initialCopy = false
        lastText = null
    }

    fun plainCopy(): String? {
        val data = clipboard.primaryClip ?: return null
        if (data.description.extras?.getBoolean("android.content.extra.IS_SENSITIVE", false) == true) return null
        if (data.itemCount != 1) return null
        return data.getItemAt(0).text?.toString()?.takeIf { it.isNotBlank() && it.length <= 100000 }
    }

    private fun sendCopy() {
        val page = syncPage ?: return
        if (page !== web || !resumed || !hasWindowFocus() || page.url != syncUrl) return
        if (initialCopy) {
            initialCopy = false
            lastText = plainCopy()
            return
        }
        val text = plainCopy() ?: return
        if (text == lastText) return
        lastText = text
        page.evaluateJavascript("window.migSendCopy?.(" + org.json.JSONObject.quote(text) + ")", null)
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) sendCopy()
    }

    private inner class Bridge {
        @JavascriptInterface
        fun battery(): Int = (getSystemService(BATTERY_SERVICE) as android.os.BatteryManager)
            .getIntProperty(android.os.BatteryManager.BATTERY_PROPERTY_CAPACITY)

        @JavascriptInterface
        fun sync(on: Boolean) = runOnUiThread {
            val page = web ?: return@runOnUiThread
            val current = page.url ?: return@runOnUiThread
            stopSync()
            if (!on || !resumed || isFinishing) return@runOnUiThread
            android.app.AlertDialog.Builder(this@MainActivity)
                .setMessage(R.string.sync_notice)
                .setNegativeButton(android.R.string.cancel, null)
                .setPositiveButton(android.R.string.ok) { _, _ ->
                    if (web === page && page.url == current && resumed) {
                        syncPage = page
                        syncUrl = current
                        initialCopy = true
                        sendCopy()
                        clipboard.addPrimaryClipChangedListener(clipListener)
                        page.evaluateJavascript("window.migSyncAllowed?.()", null)
                    }
                }.show()
        }

        @JavascriptInterface
        fun rescan() = runOnUiThread { scan() }

        /** Phone notifications on the island: on once Android's notification access is given. */
        @JavascriptInterface
        fun notifsOn(): Boolean = Notifs.allowed(this@MainActivity)

        @JavascriptInterface
        fun notifs() = runOnUiThread { Notifs.openSettings(this@MainActivity) }

        @JavascriptInterface
        fun host(): String = Pairing.url(this@MainActivity)?.let(Pairing::host) ?: ""

        /** The computer's clipboard, copied on the phone (the page's "Copy" button). */
        @JavascriptInterface
        fun copy(text: String) = runOnUiThread {
            if (syncPage != null) lastText = text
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
        box.addView(Ui.button(this, getString(R.string.paired_pc), true) { show() }, gap(36))
        box.addView(Ui.button(this, getString(R.string.retry), false) { Pairing.url(this)?.let(::connect) ?: pairScreen(null) }, gap(10))
        box.addView(Ui.button(this, getString(R.string.rescan), false) { scan() }, gap(10))
        setContentView(scroll(box))
    }

    private fun dropWeb() {
        stopSync()
        home?.close()
        home = null
        listing++
        sheet?.dismiss()
        web?.let {
            it.stopLoading()
            (it.parent as? ViewGroup)?.removeView(it)
            it.destroy()
        }
        web = null
    }

    /** Shelf files go to the phone's Download folder through the system download manager. */
    private fun download(link: String, disposition: String?, mime: String?) {
        save(listOf(link to (utf8Name(disposition) ?: URLUtil.guessFileName(link, disposition, mime))))
    }

    /** (link, file name) of each file to put in Download. */
    private fun save(files: List<Pair<String, String>>) {
        val go = {
            val ok = files.all { (link, name) ->
                runCatching {
                    val req = DownloadManager.Request(Uri.parse(link))
                        .setTitle(name)
                        .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
                        .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name)
                    (getSystemService(DOWNLOAD_SERVICE) as DownloadManager).enqueue(req)
                }.isSuccess
            }
            val what = files.singleOrNull()?.second ?: getString(R.string.n_files, files.size)
            Toast.makeText(this, if (ok) getString(R.string.downloading, what) else getString(R.string.download_error), Toast.LENGTH_SHORT).show()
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
            ?.let(::safe)
    }

    private fun safe(name: String) = name.replace(Regex("""[\\/:*?"<>|]"""), "_").ifBlank { "file" }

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
            if (w.canGoBack()) w.goBack() else show()
        }
    }

    override fun onResume() {
        super.onResume()
        resumed = true
        web?.onResume()
        home?.let { if (it.lost) show() else it.resume() }
    }

    override fun onPause() {
        resumed = false
        web?.onPause()
        home?.pause()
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
        const val SEND_FILES = 7103
        const val PICK = 7101
        const val STORAGE = 7102
        const val COVER = "cover"
    }
}
