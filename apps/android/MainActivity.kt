package com.brushquestions.authpreview

import android.graphics.Color
import android.os.Bundle
import android.view.View
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        val background = Color.rgb(243, 244, 247)
        val systemBar = SystemBarStyle.light(Color.TRANSPARENT, background)
        enableEdgeToEdge(statusBarStyle = systemBar, navigationBarStyle = systemBar)
        super.onCreate(savedInstanceState)

        val content = findViewById<View>(android.R.id.content)
        content.setBackgroundColor(background)
        ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
            val system = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val keyboard = insets.getInsets(WindowInsetsCompat.Type.ime())
            view.setPadding(system.left, system.top, system.right, maxOf(system.bottom, keyboard.bottom))
            WindowInsetsCompat.CONSUMED
        }
        ViewCompat.requestApplyInsets(content)
    }
}
