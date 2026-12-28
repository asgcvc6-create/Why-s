package com.mybrowser.app

import android.content.Intent
import android.os.Bundle

// No enableEdgeToEdge() here: it would draw the page under the status bar and hide the toolbar.
class MainActivity : TauriActivity() {
  // Implemented in Rust (src-tauri/src/lib.rs).
  private external fun nativeOpenUrl(url: String)

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    if (savedInstanceState == null) forward(intent)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    forward(intent)
  }

  private fun forward(i: Intent?) {
    val url = i?.data?.toString() ?: return
    if (i.action == Intent.ACTION_VIEW && (url.startsWith("http://") || url.startsWith("https://"))) {
      nativeOpenUrl(url)
    }
  }
}
