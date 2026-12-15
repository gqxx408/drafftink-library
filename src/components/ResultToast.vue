<script setup lang="ts">
defineProps<{ toast: { kind: 'success' | 'error' | 'info'; text: string } | null }>()
</script>

<template>
  <div v-if="toast" class="toast" :class="toast.kind">{{ toast.text }}</div>
</template>
