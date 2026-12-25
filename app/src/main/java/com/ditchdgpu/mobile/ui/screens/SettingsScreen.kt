package com.ditchdgpu.mobile.ui.screens

import android.content.Context
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.ditchdgpu.mobile.BuildConfig

private const val PREFS_NAME="ditch_mobile_settings"
private const val PREF_HOST_ENDPOINT="host_endpoint"

@Composable
fun SettingsScreen() {
    val context=LocalContext.current
    val preferences=remember {context.getSharedPreferences(PREFS_NAME,Context.MODE_PRIVATE)}
    var endpoint by remember {mutableStateOf(preferences.getString(PREF_HOST_ENDPOINT,"") ?: "")}
    var status by remember {mutableStateOf("No host endpoint saved")}
    ScreenColumn(verticalArrangement=Arrangement.spacedBy(12.dp)) {
        Eyebrow("CLIENT / CONFIGURATION")
        ScreenTitle("Settings","Configure the host address used by a future authenticated connection.")
        DataRow("APPLICATION","Ditch dGPU for Android")
        DataRow("VERSION",BuildConfig.VERSION_NAME)
        DataRow("APPEARANCE","Dark · fixed")
        OutlinedTextField(value=endpoint,onValueChange={endpoint=it},modifier=Modifier.fillMaxWidth(),
            label={Text("Host base URL")},placeholder={Text("https://192.168.1.10:8443")},singleLine=true,
            supportingText={Text("HTTP(S) URL only. Saving does not connect or authenticate.")})
        Button(onClick={
            val parsed=Uri.parse(endpoint.trim())
            val valid=parsed.scheme in listOf("http","https") && !parsed.host.isNullOrBlank() && parsed.userInfo==null
            status=if(!valid) "Invalid URL. Use an HTTP(S) URL with a hostname or IP and no embedded credentials."
            else if(preferences.edit().putString(PREF_HOST_ENDPOINT,endpoint.trim()).commit())
                "Endpoint saved locally. Host connection is not implemented."
            else "Could not persist the endpoint on this device."
        },modifier=Modifier.fillMaxWidth()){Text("Save host address")}
        Button(onClick={
            endpoint=""
            status=if(preferences.edit().remove(PREF_HOST_ENDPOINT).commit()) "Saved host address cleared" else "Could not clear saved address"
        },modifier=Modifier.fillMaxWidth()){Text("Clear saved address")}
        DataRow("HOST ENDPOINT",if(endpoint.isBlank()) "Not configured" else endpoint)
        DataRow("CONNECTION","Not connected · transport unavailable")
        DataRow("SECURE PAIRING","Not implemented")
        Text(status)
        EmptyState("Connection is configuration-only",
            "No authenticated host transport, discovery, pairing or credential vault is implemented. Saving an address does not claim that a host is reachable or trusted.")
        Eyebrow("CLIENT FOUNDATION · IN PROGRESS")
    }
}
