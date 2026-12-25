package com.ditchdgpu.mobile
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import com.ditchdgpu.mobile.ui.DitchApp
import com.ditchdgpu.mobile.ui.theme.DitchTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { DitchTheme { DitchApp() } }
    }
}
