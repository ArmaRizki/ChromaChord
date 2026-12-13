package id.chromachord

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import id.chromachord.ui.ChromaChordApp
import id.chromachord.ui.ChromaChordTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent {
            ChromaChordTheme {
                ChromaChordApp()
            }
        }
    }
}
