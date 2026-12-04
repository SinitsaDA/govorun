package ru.sinitsada.govorun.ime

enum class KeyboardLang(val label: String, val spaceLabel: String) {
    RU("RU", "Русский"),
    EN("EN", "English")
}

enum class KeyboardMode {
    LETTERS,
    SYMBOLS_1,
    SYMBOLS_2,
    EMOJI
}

enum class ShiftState {
    LOWER,
    SHIFTED,
    CAPS_LOCK
}

data class KeySpec(
    val primary: String,
    val secondary: String? = null, // Shown as tiny corner hint & inserted on long-press
    val weight: Float = 1f
)

object KeyboardLayouts {
    val numberRow: List<KeySpec> = listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", "0")
        .map { KeySpec(it) }

    val ruRows: List<List<KeySpec>> = listOf(
        listOf(
            KeySpec("й"), KeySpec("ц"), KeySpec("у"), KeySpec("к"), KeySpec("е", "ё"),
            KeySpec("н"), KeySpec("г"), KeySpec("ш"), KeySpec("щ"), KeySpec("з"), KeySpec("х")
        ),
        listOf(
            KeySpec("ф"), KeySpec("ы"), KeySpec("в"), KeySpec("а"), KeySpec("п"),
            KeySpec("р"), KeySpec("о"), KeySpec("л"), KeySpec("д"), KeySpec("ж"), KeySpec("э")
        ),
        listOf(
            KeySpec("я"), KeySpec("ч"), KeySpec("с"), KeySpec("м"), KeySpec("и"),
            KeySpec("т"), KeySpec("ь", "ъ"), KeySpec("б"), KeySpec("ю")
        )
    )

    val enRows: List<List<KeySpec>> = listOf(
        listOf(
            KeySpec("q"), KeySpec("w"), KeySpec("e"), KeySpec("r"), KeySpec("t"),
            KeySpec("y"), KeySpec("u"), KeySpec("i"), KeySpec("o"), KeySpec("p")
        ),
        listOf(
            KeySpec("a"), KeySpec("s"), KeySpec("d"), KeySpec("f"), KeySpec("g"),
            KeySpec("h"), KeySpec("j"), KeySpec("k"), KeySpec("l")
        ),
        listOf(
            KeySpec("z"), KeySpec("x"), KeySpec("c"), KeySpec("v"), KeySpec("b"),
            KeySpec("n"), KeySpec("m")
        )
    )

    val symbolsPage1: List<List<KeySpec>> = listOf(
        listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", "0").map { KeySpec(it) },
        listOf("@", "#", "₽", "_", "&", "-", "+", "(", ")", "/").map { KeySpec(it) },
        listOf("*", "\"", "'", ":", ";", "!", "?", "%").map { KeySpec(it) }
    )

    val symbolsPage2: List<List<KeySpec>> = listOf(
        listOf("~", "`", "|", "•", "√", "π", "÷", "×", "§", "№").map { KeySpec(it) },
        listOf("€", "¥", "$", "£", "^", "°", "=", "{", "}", "\\").map { KeySpec(it) },
        listOf("«", "»", "<", ">", "[", "]", "—", "…").map { KeySpec(it) }
    )

    val quickEmojis: List<String> = listOf(
        "😀", "😂", "😊", "🥰", "😍", "🤔", "😎", "🤩",
        "😅", "😭", "😡", "🤯", "😴", "🥳", "🤗", "🙏",
        "👍", "👎", "👌", "👏", "🤝", "💪", "✌️", "🔥",
        "❤️", "💔", "✨", "🎉", "💯", "⭐", "✅", "❌",
        "🚀", "💡", "⚡", "📌", "📎", "📱", "💻", "☕"
    )
}
