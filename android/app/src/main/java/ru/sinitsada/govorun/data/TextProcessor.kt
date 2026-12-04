package ru.sinitsada.govorun.data

import ru.sinitsada.govorun.model.ReplacementRule

object TextProcessor {
    fun apply(
        rawText: String,
        replacements: List<ReplacementRule>,
        appendTrailingSpace: Boolean
    ): String {
        var result = rawText.trim()
        if (result.isEmpty()) return ""

        for (rule in replacements) {
            if (!rule.enabled || rule.from.isEmpty()) continue
            result = result.replace(
                oldValue = rule.from,
                newValue = rule.to,
                ignoreCase = rule.caseInsensitive
            )
        }

        return if (appendTrailingSpace) "$result " else result
    }
}
