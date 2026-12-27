package ru.sinitsada.govorun.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.VerifiedUser
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import ru.sinitsada.govorun.data.ModelsUiState
import ru.sinitsada.govorun.data.RemoteAppRelease
import ru.sinitsada.govorun.model.RemoteTinyAsrModel
import ru.sinitsada.govorun.ui.theme.GovorunCoral
import ru.sinitsada.govorun.ui.theme.GovorunEmerald

@Composable
fun ModelsScreen(
    uiState: ModelsUiState,
    activeModelId: String,
    offlineMode: Boolean,
    onCheckUpdates: () -> Unit,
    onInstallAppUpdate: (RemoteAppRelease) -> Unit,
    onOpenUrl: (String) -> Unit,
    onDownloadModel: (RemoteTinyAsrModel) -> Unit,
    onSelectModel: (String) -> Unit,
    onDeleteModel: (String) -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        if (uiState.hasAppUpdate) {
            val rel = uiState.latestAppRelease
            if (rel != null) {
                Card(
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.primaryContainer),
                    shape = RoundedCornerShape(20.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = "Доступна новая версия Говоруна v${rel.version}",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                    color = MaterialTheme.colorScheme.onPrimaryContainer
                                )
                                Text(
                                    text = "Текущая версия: v${uiState.currentAppVersion}",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onPrimaryContainer.copy(alpha = 0.8f)
                                )
                            }
                            Spacer(modifier = Modifier.width(8.dp))
                            val canInstallInApp = !rel.apkUrl.isNullOrBlank() && !rel.shaSumsUrl.isNullOrBlank()
                            Button(
                                onClick = {
                                    if (canInstallInApp) onInstallAppUpdate(rel) else onOpenUrl(rel.htmlUrl)
                                },
                                enabled = !uiState.isDownloadingAppUpdate && !offlineMode
                            ) {
                                Text(
                                    when {
                                        uiState.isDownloadingAppUpdate -> "Загрузка…"
                                        canInstallInApp -> "Обновить"
                                        else -> "Открыть релиз"
                                    }
                                )
                            }
                        }
                        if (uiState.isDownloadingAppUpdate) {
                            if (uiState.appUpdateProgress < 0f) {
                                LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                            } else {
                                LinearProgressIndicator(
                                    progress = { uiState.appUpdateProgress.coerceIn(0f, 1f) },
                                    modifier = Modifier.fillMaxWidth()
                                )
                            }
                        }
                        if (!uiState.appUpdateStatus.isNullOrBlank()) {
                            Text(
                                text = uiState.appUpdateStatus,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onPrimaryContainer
                            )
                        }
                        if (!uiState.appUpdateError.isNullOrBlank()) {
                            Text(
                                text = uiState.appUpdateError,
                                style = MaterialTheme.typography.bodySmall,
                                color = GovorunCoral
                            )
                        }
                    }
                }
            }
        }

        // Header + check button
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            shape = RoundedCornerShape(20.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Языковые пакеты и обновления",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold
                        )
                        val commit = uiState.buildInfo?.tinyasrCommit?.take(7) ?: "local"
                        Text(
                            text = "Версия v${uiState.currentAppVersion} · движок $commit · проверка файла",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                    FilledTonalButton(
                        onClick = onCheckUpdates,
                        enabled = !uiState.isChecking && !offlineMode
                    ) {
                        if (uiState.isChecking) {
                            CircularProgressIndicator(strokeWidth = 2.dp, modifier = Modifier.size(16.dp))
                        } else {
                            Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(18.dp))
                        }
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Проверить")
                    }
                }

                if (offlineMode) {
                    Text(
                        text = "Включён режим «Полностью офлайн» — сетевые проверки отключены в Настройках.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                if (!uiState.infoBanner.isNullOrBlank()) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(
                            imageVector = Icons.Rounded.VerifiedUser,
                            contentDescription = null,
                            tint = GovorunEmerald,
                            modifier = Modifier.size(16.dp)
                        )
                        Spacer(modifier = Modifier.width(6.dp))
                        Text(
                            text = uiState.infoBanner,
                            style = MaterialTheme.typography.bodySmall,
                            color = GovorunEmerald
                        )
                    }
                }

                if (!uiState.lastCheckError.isNullOrBlank()) {
                    Text(
                        text = uiState.lastCheckError,
                        style = MaterialTheme.typography.bodySmall,
                        color = GovorunCoral
                    )
                }
            }
        }

        // Silero VAD update card if available
        val vad = uiState.remoteVad
        if (vad != null && uiState.hasVadUpdate) {
            ModelRowCard(
                id = "silero_vad",
                description = "Детектор голосовой активности (Silero VAD)",
                sizeText = vad.humanSize,
                isInstalled = true,
                isActive = false,
                hasUpdate = true,
                isDownloading = uiState.downloadingModelId == vad.id,
                downloadProgress = uiState.downloadProgress,
                downloadDisabled = offlineMode || (uiState.downloadingModelId != null),
                canDelete = false,
                onDownload = { onDownloadModel(vad) },
                onSelect = {},
                onDelete = {}
            )
        }

        // Merge installed + remote models cleanly
        val remoteById = uiState.remoteModels.associateBy { it.id }
        val allIds = (uiState.installedModels.keys + uiState.remoteModels.map { it.id })
            .distinct()
            .sortedWith(compareBy<String> { if (it == activeModelId) 0 else if (it == "en-ru-uk") 1 else 2 }.thenBy { it })

        for (id in allIds) {
            val remote = remoteById[id]
            val installed = uiState.installedModels[id]
            val description = remote?.humanDescription ?: RemoteTinyAsrModel(id, "", "", 0, "", "").humanDescription
            val sizeText = remote?.humanSize ?: if (installed?.isBundled == true) "Встроена" else "Локально"

            ModelRowCard(
                id = id,
                description = description,
                sizeText = sizeText,
                isInstalled = installed != null,
                isActive = id == activeModelId,
                hasUpdate = uiState.hasUpdate(id),
                isDownloading = uiState.downloadingModelId == id,
                downloadProgress = uiState.downloadProgress,
                downloadDisabled = offlineMode || (uiState.downloadingModelId != null),
                canDelete = installed != null && id != activeModelId && id != "en-ru-uk",
                onDownload = { if (remote != null) onDownloadModel(remote) },
                onSelect = { onSelectModel(id) },
                onDelete = { onDeleteModel(id) }
            )
        }

        if (uiState.remoteModels.isEmpty() && !uiState.isChecking) {
            Text(
                text = "Нажмите «Проверить», чтобы увидеть все 38 языковых пакетов из dkaraush/tinyasr.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 4.dp)
            )
        }
    }
}

@Composable
private fun ModelRowCard(
    id: String,
    description: String,
    sizeText: String,
    isInstalled: Boolean,
    isActive: Boolean,
    hasUpdate: Boolean,
    isDownloading: Boolean,
    downloadProgress: Float,
    downloadDisabled: Boolean,
    canDelete: Boolean,
    onDownload: () -> Unit,
    onSelect: () -> Unit,
    onDelete: () -> Unit
) {
    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = id,
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.Bold
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = sizeText,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        if (isActive) {
                            Spacer(modifier = Modifier.width(6.dp))
                            Icon(
                                imageVector = Icons.Rounded.CheckCircle,
                                contentDescription = "Активна",
                                tint = GovorunEmerald,
                                modifier = Modifier.size(16.dp)
                            )
                        }
                    }
                    Text(
                        text = description,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                if (canDelete && !isDownloading) {
                    IconButton(onClick = onDelete) {
                        Icon(
                            imageVector = Icons.Rounded.DeleteOutline,
                            contentDescription = "Удалить модель",
                            tint = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }

                when {
                    isDownloading -> {
                        Text(
                            text = if (downloadProgress < 0f) "…" else "${(downloadProgress * 100).toInt()}%",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.primary
                        )
                    }
                    !isInstalled -> {
                        Button(onClick = onDownload, enabled = !downloadDisabled) {
                            Icon(Icons.Rounded.Download, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(modifier = Modifier.width(4.dp))
                            Text("Скачать")
                        }
                    }
                    hasUpdate -> {
                        Button(onClick = onDownload, enabled = !downloadDisabled) {
                            Text("Обновить")
                        }
                    }
                    !isActive && id != "silero_vad" -> {
                        FilledTonalButton(onClick = onSelect) {
                            Text("Выбрать")
                        }
                    }
                    isActive -> {
                        Text(
                            text = "Активна",
                            style = MaterialTheme.typography.labelMedium,
                            color = GovorunEmerald,
                            fontWeight = FontWeight.SemiBold
                        )
                    }
                }
            }

            if (isDownloading) {
                if (downloadProgress < 0f) {
                    LinearProgressIndicator(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(6.dp)
                    )
                } else {
                    LinearProgressIndicator(
                        progress = { downloadProgress.coerceIn(0f, 1f) },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(6.dp)
                    )
                }
            }
        }
    }
}
