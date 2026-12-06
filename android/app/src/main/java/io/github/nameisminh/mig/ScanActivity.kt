package io.github.nameisminh.mig

import android.os.Bundle
import com.journeyapps.barcodescanner.CaptureActivity
import com.journeyapps.barcodescanner.DecoratedBarcodeView
import com.journeyapps.barcodescanner.camera.CameraSettings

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
