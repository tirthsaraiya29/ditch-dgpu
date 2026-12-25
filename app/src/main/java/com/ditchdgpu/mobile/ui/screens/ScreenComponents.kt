package com.ditchdgpu.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ditchdgpu.mobile.ui.theme.BorderSubtle
import com.ditchdgpu.mobile.ui.theme.SurfacePrimary
import com.ditchdgpu.mobile.ui.theme.TextMuted
import com.ditchdgpu.mobile.ui.theme.TextPrimary
import com.ditchdgpu.mobile.ui.theme.TextSecondary
import com.ditchdgpu.mobile.ui.theme.Warning

@Composable
internal fun ScreenColumn(content: @Composable () -> Unit) {
    Column(
        modifier = Modifier.fillMaxWidth().background(Color(0xFF090909))
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 22.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp)
    ) { content() }
}

@Composable
internal fun Eyebrow(text: String) {
    Text(text, color = TextMuted, fontSize = 10.sp, fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium, letterSpacing = 1.3.sp)
}

@Composable
internal fun ScreenTitle(title: String, subtitle: String) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(title, color = TextPrimary, fontSize = 25.sp, fontWeight = FontWeight.Medium,
            letterSpacing = (-0.6).sp)
        Text(subtitle, color = TextSecondary, fontSize = 13.sp, lineHeight = 19.sp)
    }
}

@Composable
internal fun HostStatusLine() {
    Row(
        modifier = Modifier.fillMaxWidth().background(SurfacePrimary)
            .padding(horizontal = 12.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Spacer(modifier = Modifier.size(6.dp).clip(CircleShape).background(Warning))
            Text("HOST", color = TextSecondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace)
        }
        Text("NOT CONNECTED", color = Warning, fontSize = 10.sp,
            fontFamily = FontFamily.Monospace, letterSpacing = 0.6.sp)
    }
}

@Composable
internal fun EmptyState(title: String, detail: String) {
    Column(modifier = Modifier.fillMaxWidth().padding(vertical = 30.dp),
        verticalArrangement = Arrangement.spacedBy(9.dp), horizontalAlignment = Alignment.Start) {
        Text(title, color = TextPrimary, fontSize = 16.sp, fontWeight = FontWeight.Medium)
        Text(detail, color = TextSecondary, fontSize = 13.sp, lineHeight = 19.sp)
    }
}

@Composable
internal fun DataRow(label: String, value: String) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(label, color = TextSecondary, fontSize = 12.sp)
            Text(value, color = TextMuted, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        }
        HorizontalDivider(color = BorderSubtle, thickness = 1.dp)
    }
}
