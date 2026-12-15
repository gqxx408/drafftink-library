<script setup lang="ts">
import type { IdentificationEvent, ReaderHealth } from '../types/api'
defineProps<{ status: ReaderHealth | null; lastEvent: IdentificationEvent | null }>()
</script>

<template>
  <div class="panel row" style="justify-content: space-between">
    <div class="row">
      <span class="badge" :class="status?.running ? 'ok' : 'warn'">
        {{ status?.running ? '识别器在线' : '识别器离线' }}
      </span>
      <span class="muted">{{ status?.device || '未连接设备' }}</span>
    </div>
    <div class="muted mono">
      {{ lastEvent ? `${lastEvent.source} · ${lastEvent.rawCode} · ${lastEvent.capturedAt}` : '等待识别…' }}
    </div>
  </div>
</template>
