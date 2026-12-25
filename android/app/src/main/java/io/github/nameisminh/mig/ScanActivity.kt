package io.github.nameisminh.mig

import android.app.Activity
import android.app.AlertDialog
import android.os.Bundle
import com.google.zxing.integration.android.IntentIntegrator
import com.journeyapps.barcodescanner.CaptureActivity
import com.journeyapps.barcodescanner.DecoratedBarcodeView
import com.journeyapps.barcodescanner.camera.CameraSettings

/** Scan a QR code once the camera is agreed to; [a] gets it in onActivityResult. */
fun scanQr(a: Activity) {
    AlertDialog.Builder(a)
        .setMessage(R.string.camera_notice)
        .setNegativeButton(android.R.string.cancel, null)
        .setPositiveButton(android.R.string.ok) { _, _ ->
            IntentIntegrator(a)
                .setDesiredBarcodeFormats(IntentIntegrator.QR_CODE)
                .setPrompt(a.getString(R.string.scan_prompt))
                .setBeepEnabled(false)
                .setOrientationLocked(false)
                .setCaptureActivity(ScanActivity::class.java)
                // DecodeHintManager turns this extra into DecodeHintType.TRY_HARDER
                .addExtra("TRY_HARDER", true)
                .initiateScan()
        }
        .show()
}

/**
 * The QR scanner, tuned for a code on a computer screen held close:
 * - the library only decodes inside the viewfinder box (10 % margin each side by default), so
 *   up close the code overflowed it and was never read: the box now fills almost the whole view;
 * - continuous autofocus instead of the old focus-every-2-seconds, so near codes get sharp.
 */
class ScanActivity : CaptureActivity() {
    private lateinit var view: DecoratedBarcodeView

    override fun initializeContent(): DecoratedBarcodeView {
        view = super.initializeContent()
        return view
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        // super.onCreate builds the view and applies the intent's camera settings; tune after
        super.onCreate(savedInstanceState)
        val bv = view.barcodeView
        bv.marginFraction = 0.02
        bv.cameraSettings = bv.cameraSettings.apply {
            isAutoFocusEnabled = true
            isContinuousFocusEnabled = true
            focusMode = CameraSettings.FocusMode.CONTINUOUS
            isBarcodeSceneModeEnabled = true
        }
    }
}
