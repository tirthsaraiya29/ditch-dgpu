package com.ditchdgpu.mobile.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

@Composable
fun UiIcon(
    name: String,
    tint: Color,
    modifier: Modifier = Modifier,
    size: Dp = 20.dp,
) {
    Canvas(modifier = modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        val stroke = Stroke(width = w * 0.085f, cap = StrokeCap.Round, join = StrokeJoin.Round)
        when (name) {
            "menu" -> {
                drawLine(tint, Offset(w * 0.16f, h * 0.28f), Offset(w * 0.84f, h * 0.28f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.16f, h * 0.50f), Offset(w * 0.84f, h * 0.50f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.16f, h * 0.72f), Offset(w * 0.62f, h * 0.72f), stroke.width, StrokeCap.Round)
            }
            "back" -> {
                val p = Path().apply {
                    moveTo(w * 0.62f, h * 0.20f)
                    lineTo(w * 0.28f, h * 0.50f)
                    lineTo(w * 0.62f, h * 0.80f)
                }
                drawPath(p, tint, style = stroke)
            }
            "chevron" -> {
                val p = Path().apply {
                    moveTo(w * 0.38f, h * 0.22f)
                    lineTo(w * 0.66f, h * 0.50f)
                    lineTo(w * 0.38f, h * 0.78f)
                }
                drawPath(p, tint, style = stroke)
            }
            "chevron_down" -> {
                val p = Path().apply {
                    moveTo(w * 0.24f, h * 0.38f)
                    lineTo(w * 0.50f, h * 0.64f)
                    lineTo(w * 0.76f, h * 0.38f)
                }
                drawPath(p, tint, style = stroke)
            }
            "plus" -> {
                drawLine(tint, Offset(w * 0.50f, h * 0.18f), Offset(w * 0.50f, h * 0.82f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.18f, h * 0.50f), Offset(w * 0.82f, h * 0.50f), stroke.width, StrokeCap.Round)
            }
            "search" -> {
                drawCircle(tint, radius = w * 0.28f, center = Offset(w * 0.44f, h * 0.44f), style = stroke)
                drawLine(tint, Offset(w * 0.64f, h * 0.64f), Offset(w * 0.86f, h * 0.86f), stroke.width, StrokeCap.Round)
            }
            "folder" -> {
                val p = Path().apply {
                    moveTo(w * 0.14f, h * 0.28f)
                    lineTo(w * 0.40f, h * 0.28f)
                    lineTo(w * 0.50f, h * 0.40f)
                    lineTo(w * 0.86f, h * 0.40f)
                    lineTo(w * 0.86f, h * 0.78f)
                    lineTo(w * 0.14f, h * 0.78f)
                    close()
                }
                drawPath(p, tint, style = stroke)
            }
            "check" -> {
                val p = Path().apply {
                    moveTo(w * 0.20f, h * 0.52f)
                    lineTo(w * 0.42f, h * 0.74f)
                    lineTo(w * 0.82f, h * 0.28f)
                }
                drawPath(p, tint, style = stroke)
            }
            "arrow_up" -> {
                drawLine(tint, Offset(w * 0.50f, h * 0.78f), Offset(w * 0.50f, h * 0.22f), stroke.width, StrokeCap.Round)
                val p = Path().apply {
                    moveTo(w * 0.26f, h * 0.44f)
                    lineTo(w * 0.50f, h * 0.20f)
                    lineTo(w * 0.74f, h * 0.44f)
                }
                drawPath(p, tint, style = stroke)
            }
            "mic" -> {
                drawRoundRect(
                    tint,
                    topLeft = Offset(w * 0.36f, h * 0.14f),
                    size = Size(w * 0.28f, h * 0.44f),
                    cornerRadius = CornerRadius(w * 0.14f, w * 0.14f),
                    style = stroke,
                )
                val arc = Path().apply {
                    moveTo(w * 0.24f, h * 0.48f)
                    cubicTo(w * 0.24f, h * 0.74f, w * 0.76f, h * 0.74f, w * 0.76f, h * 0.48f)
                }
                drawPath(arc, tint, style = stroke)
                drawLine(tint, Offset(w * 0.50f, h * 0.68f), Offset(w * 0.50f, h * 0.86f), stroke.width, StrokeCap.Round)
            }
            "gear" -> {
                drawCircle(tint, radius = w * 0.18f, center = Offset(w * 0.5f, h * 0.5f), style = stroke)
                drawCircle(tint, radius = w * 0.34f, center = Offset(w * 0.5f, h * 0.5f), style = Stroke(w * 0.07f))
                for (i in 0 until 8) {
                    val angle = Math.toRadians(i * 45.0)
                    val x1 = w * 0.5f + (w * 0.33f * kotlin.math.cos(angle)).toFloat()
                    val y1 = h * 0.5f + (h * 0.33f * kotlin.math.sin(angle)).toFloat()
                    val x2 = w * 0.5f + (w * 0.44f * kotlin.math.cos(angle)).toFloat()
                    val y2 = h * 0.5f + (h * 0.44f * kotlin.math.sin(angle)).toFloat()
                    drawLine(tint, Offset(x1, y1), Offset(x2, y2), w * 0.09f, StrokeCap.Round)
                }
            }
            "compose" -> {
                drawRoundRect(
                    tint,
                    topLeft = Offset(w * 0.16f, h * 0.24f),
                    size = Size(w * 0.60f, h * 0.60f),
                    cornerRadius = CornerRadius(w * 0.10f),
                    style = stroke,
                )
                drawLine(tint, Offset(w * 0.46f, h * 0.54f), Offset(w * 0.84f, h * 0.16f), stroke.width, StrokeCap.Round)
            }
            "copy" -> {
                drawRoundRect(
                    tint,
                    topLeft = Offset(w * 0.30f, h * 0.30f),
                    size = Size(w * 0.52f, h * 0.54f),
                    cornerRadius = CornerRadius(w * 0.08f),
                    style = stroke,
                )
                drawLine(tint, Offset(w * 0.22f, h * 0.66f), Offset(w * 0.18f, h * 0.66f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.18f, h * 0.66f), Offset(w * 0.18f, h * 0.18f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.18f, h * 0.18f), Offset(w * 0.66f, h * 0.18f), stroke.width, StrokeCap.Round)
            }
            "sparkles" -> {
                val p = Path().apply {
                    moveTo(w * 0.50f, h * 0.14f)
                    lineTo(w * 0.59f, h * 0.41f)
                    lineTo(w * 0.86f, h * 0.50f)
                    lineTo(w * 0.59f, h * 0.59f)
                    lineTo(w * 0.50f, h * 0.86f)
                    lineTo(w * 0.41f, h * 0.59f)
                    lineTo(w * 0.14f, h * 0.50f)
                    lineTo(w * 0.41f, h * 0.41f)
                    close()
                }
                drawPath(p, tint, style = stroke)
            }
            "refresh" -> {
                drawArc(
                    color = tint,
                    startAngle = 30f,
                    sweepAngle = 290f,
                    useCenter = false,
                    topLeft = Offset(w * 0.18f, h * 0.18f),
                    size = Size(w * 0.64f, h * 0.64f),
                    style = stroke,
                )
                drawLine(tint, Offset(w * 0.68f, h * 0.16f), Offset(w * 0.82f, h * 0.30f), stroke.width, StrokeCap.Round)
            }
            "cloud_off" -> {
                drawRoundRect(
                    tint,
                    topLeft = Offset(w * 0.16f, h * 0.38f),
                    size = Size(w * 0.68f, h * 0.34f),
                    cornerRadius = CornerRadius(w * 0.17f),
                    style = stroke,
                )
                drawLine(tint, Offset(w * 0.18f, h * 0.18f), Offset(w * 0.82f, h * 0.82f), stroke.width, StrokeCap.Round)
            }
            "speaker" -> {
                val p = Path().apply {
                    moveTo(w * 0.18f, h * 0.40f)
                    lineTo(w * 0.36f, h * 0.40f)
                    lineTo(w * 0.56f, h * 0.22f)
                    lineTo(w * 0.56f, h * 0.78f)
                    lineTo(w * 0.36f, h * 0.60f)
                    lineTo(w * 0.18f, h * 0.60f)
                    close()
                }
                drawPath(p, tint, style = stroke)
                drawLine(tint, Offset(w * 0.72f, h * 0.36f), Offset(w * 0.72f, h * 0.64f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.84f, h * 0.26f), Offset(w * 0.84f, h * 0.74f), stroke.width, StrokeCap.Round)
            }
            "palette" -> {
                drawCircle(tint, radius = w * 0.34f, center = Offset(w * 0.5f, h * 0.5f), style = stroke)
                drawCircle(tint, radius = w * 0.06f, center = Offset(w * 0.38f, h * 0.42f))
                drawCircle(tint, radius = w * 0.06f, center = Offset(w * 0.58f, h * 0.38f))
                drawCircle(tint, radius = w * 0.06f, center = Offset(w * 0.60f, h * 0.58f))
            }
            "globe" -> {
                drawCircle(tint, radius = w * 0.34f, center = Offset(w * 0.5f, h * 0.5f), style = stroke)
                drawLine(tint, Offset(w * 0.16f, h * 0.5f), Offset(w * 0.84f, h * 0.5f), w * 0.06f)
                drawOval(
                    tint,
                    topLeft = Offset(w * 0.34f, h * 0.16f),
                    size = Size(w * 0.32f, h * 0.68f),
                    style = Stroke(w * 0.06f),
                )
            }
            "bell" -> {
                val p = Path().apply {
                    moveTo(w * 0.24f, h * 0.68f)
                    lineTo(w * 0.76f, h * 0.68f)
                    lineTo(w * 0.68f, h * 0.38f)
                    cubicTo(w * 0.68f, h * 0.20f, w * 0.32f, h * 0.20f, w * 0.32f, h * 0.38f)
                    close()
                }
                drawPath(p, tint, style = stroke)
                drawLine(tint, Offset(w * 0.44f, h * 0.80f), Offset(w * 0.56f, h * 0.80f), stroke.width, StrokeCap.Round)
            }
            "flask" -> {
                val p = Path().apply {
                    moveTo(w * 0.38f, h * 0.18f)
                    lineTo(w * 0.62f, h * 0.18f)
                    moveTo(w * 0.42f, h * 0.18f)
                    lineTo(w * 0.42f, h * 0.42f)
                    lineTo(w * 0.20f, h * 0.80f)
                    lineTo(w * 0.80f, h * 0.80f)
                    lineTo(w * 0.58f, h * 0.42f)
                    lineTo(w * 0.58f, h * 0.18f)
                }
                drawPath(p, tint, style = stroke)
            }
            "code" -> {
                val l = Path().apply {
                    moveTo(w * 0.36f, h * 0.28f)
                    lineTo(w * 0.14f, h * 0.50f)
                    lineTo(w * 0.36f, h * 0.72f)
                }
                val r = Path().apply {
                    moveTo(w * 0.64f, h * 0.28f)
                    lineTo(w * 0.86f, h * 0.50f)
                    lineTo(w * 0.64f, h * 0.72f)
                }
                drawPath(l, tint, style = stroke)
                drawPath(r, tint, style = stroke)
            }
            "wave" -> {
                drawLine(tint, Offset(w * 0.18f, h * 0.42f), Offset(w * 0.18f, h * 0.58f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.34f, h * 0.24f), Offset(w * 0.34f, h * 0.76f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.50f, h * 0.16f), Offset(w * 0.50f, h * 0.84f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.66f, h * 0.28f), Offset(w * 0.66f, h * 0.72f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.82f, h * 0.42f), Offset(w * 0.82f, h * 0.58f), stroke.width, StrokeCap.Round)
            }
            "inbox" -> {
                drawRoundRect(
                    tint,
                    topLeft = Offset(w * 0.16f, h * 0.22f),
                    size = Size(w * 0.68f, h * 0.56f),
                    cornerRadius = CornerRadius(w * 0.10f),
                    style = stroke,
                )
                drawLine(tint, Offset(w * 0.16f, h * 0.54f), Offset(w * 0.84f, h * 0.54f), stroke.width)
            }
            "close" -> {
                drawLine(tint, Offset(w * 0.24f, h * 0.24f), Offset(w * 0.76f, h * 0.76f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.76f, h * 0.24f), Offset(w * 0.24f, h * 0.76f), stroke.width, StrokeCap.Round)
            }
            "trash" -> {
                drawLine(tint, Offset(w * 0.18f, h * 0.26f), Offset(w * 0.82f, h * 0.26f), stroke.width, StrokeCap.Round)
                drawLine(tint, Offset(w * 0.36f, h * 0.16f), Offset(w * 0.64f, h * 0.16f), stroke.width, StrokeCap.Round)
                val body = Path().apply {
                    moveTo(w * 0.26f, h * 0.26f)
                    lineTo(w * 0.30f, h * 0.82f)
                    lineTo(w * 0.70f, h * 0.82f)
                    lineTo(w * 0.74f, h * 0.26f)
                }
                drawPath(body, tint, style = stroke)
            }
            else -> {
                drawCircle(tint, radius = w * 0.30f, center = Offset(w * 0.5f, h * 0.5f), style = stroke)
            }
        }
    }
}
