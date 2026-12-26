package sh.obscura.android.demo

import android.os.Bundle
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.launch
import sh.obscura.android.ObscuraBrowser
import sh.obscura.android.ObscuraConfig

class MainActivity : AppCompatActivity() {
    private var browser: ObscuraBrowser? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(36, 48, 36, 36)
        }

        val title = TextView(this).apply {
            text = "Obscura Android Engine"
            textSize = 22f
        }

        val urlInput = EditText(this).apply {
            hint = "https://example.com"
            setText("https://example.com")
        }

        val jsInput = EditText(this).apply {
            hint = "JS expression (e.g. document.title)"
            setText("document.title")
        }

        val stealthCheck = CheckBox(this).apply {
            text = "Stealth Mode (Android Fingerprint)"
            isChecked = true
        }

        val runButton = Button(this).apply {
            text = "Navigate & Evaluate"
        }

        val outputText = TextView(this).apply {
            text = "Ready."
            textSize = 13f
            setPadding(0, 24, 0, 0)
        }

        val scroll = ScrollView(this).apply {
            addView(outputText)
        }

        root.addView(title)
        root.addView(urlInput)
        root.addView(jsInput)
        root.addView(stealthCheck)
        root.addView(runButton)
        root.addView(scroll, LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            0,
            1f,
        ))
        setContentView(root)

        runButton.setOnClickListener {
            val targetUrl = urlInput.text.toString().trim()
            val script = jsInput.text.toString().trim()
            val stealth = stealthCheck.isChecked

            runButton.isEnabled = false
            outputText.text = "Running Obscura session..."

            lifecycleScope.launch {
                try {
                    browser?.close()
                    val instance = ObscuraBrowser.create(
                        ObscuraConfig(
                            stealth = stealth,
                            storageDir = filesDir.absolutePath,
                        ),
                    )
                    browser = instance

                    instance.newPage().use { page ->
                        val finalUrl = page.goto(targetUrl)
                        page.settle(500)
                        val evalResult = if (script.isNotEmpty()) page.evaluate(script) else null
                        val html = page.content()

                        outputText.text = buildString {
                            appendLine("URL: $finalUrl")
                            appendLine("JS Result: $evalResult")
                            appendLine("--- HTML (${html.length} chars) ---")
                            appendLine(html.take(4000))
                        }
                    }
                } catch (e: Throwable) {
                    outputText.text = "Error: ${e.message}\n${e.stackTraceToString()}"
                } finally {
                    runButton.isEnabled = true
                }
            }
        }
    }

    override fun onDestroy() {
        browser?.close()
        browser = null
        super.onDestroy()
    }
}
