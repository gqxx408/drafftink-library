<script setup lang="ts">
import type { SessionView } from '../types/api'
defineProps<{ session: SessionView | null }>()
</script>

<template>
  <div class="slots">
    <div class="slot" :class="{ filled: session?.borrower }">
      <div class="label">借书卡</div>
      <div class="value">{{ session?.borrower?.name || '待扫描' }}</div>
      <div v-if="session?.borrower" class="muted">#{{ session.borrower.id }}</div>
    </div>
    <div class="slot" :class="{ filled: session?.book }">
      <div class="label">图书</div>
      <div class="value">{{ session?.book?.title || '待扫描' }}</div>
      <div v-if="session?.book" class="muted">#{{ session.book.id }}</div>
    </div>
  </div>
</template>
