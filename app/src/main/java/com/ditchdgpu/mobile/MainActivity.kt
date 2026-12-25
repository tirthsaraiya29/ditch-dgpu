package com.ditchdgpu.mobile

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.mutableStateOf
import com.ditchdgpu.mobile.ui.DitchApp

class MainActivity : ComponentActivity() {
    private val pendingPairUri = mutableStateOf<Uri?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        capturePairIntent(intent)
        setContent {
            DitchApp(
                pairUri = pendingPairUri.value,
                onPairUriConsumed = { pendingPairUri.value = null },
            )
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        capturePairIntent(intent)
    }

    private fun capturePairIntent(intent: Intent?) {
        val data = intent?.data ?: return
        if (data.scheme == "ditchpair" && data.host == "pair") {
            pendingPairUri.value = data
        }
    }
}
