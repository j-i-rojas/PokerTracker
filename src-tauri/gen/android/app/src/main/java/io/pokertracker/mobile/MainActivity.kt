package io.pokertracker.mobile

import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.view.WindowManager
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  private var cast: Cast? = null
  private var isStarted = false

  override fun onCreate(savedInstanceState: Bundle?) {
    // Light system bar icons, because the area behind the bars is black.
    enableEdgeToEdge(
      statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
      navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
    )
    super.onCreate(savedInstanceState)

    // Keep the page clear of the system bars, camera cutouts and the keyboard.
    val content = findViewById<View>(android.R.id.content)
    content.setBackgroundColor(Color.BLACK)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val covered = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or
          WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime()
      )
      view.setPadding(covered.left, covered.top, covered.right, covered.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(SheetBack(webView), "AndroidSheet")
    webView.addJavascriptInterface(ScreenLock(), "AndroidScreen")
    cast?.onDestroy()
    cast = Cast(this, webView).also {
      webView.addJavascriptInterface(it, "AndroidCast")
      if (isStarted) it.onStart()
    }
  }

  override fun onStart() {
    super.onStart()
    isStarted = true
    cast?.onStart()
  }

  override fun onStop() {
    isStarted = false
    cast?.onStop()
    super.onStop()
  }

  override fun onDestroy() {
    cast?.onDestroy()
    super.onDestroy()
  }

  /** Lets the page keep the screen on. `ui/src/screen_lock.rs` calls it. */
  private inner class ScreenLock {
    @JavascriptInterface
    fun keepOn(on: Boolean) = runOnUiThread {
      if (on) {
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
      } else {
        window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
      }
    }
  }

  /** While the page shows a sheet, Back closes it instead of leaving the screen. */
  private inner class SheetBack(private val webView: WebView) {
    private val callback = object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        // What the Escape key does. `ui/src/components/sheet.rs` listens for it.
        webView.evaluateJavascript(
          "document.querySelector('dialog[open]')?.dispatchEvent(new Event('cancel'))",
          null,
        )
      }
    }

    @JavascriptInterface
    fun setOpen(open: Boolean) = runOnUiThread {
      // The callback added last goes first, so it is added each time.
      callback.remove()
      if (open) onBackPressedDispatcher.addCallback(this@MainActivity, callback)
    }
  }
}
