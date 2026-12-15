<script setup lang="ts" generic="T extends { id: number }">
defineProps<{
  columns: Array<{ key: string; label: string }>
  rows: T[]
}>()
defineEmits<{ (e: 'row-click', row: T): void }>()
</script>

<template>
  <table>
    <thead>
      <tr><th v-for="c in columns" :key="c.key">{{ c.label }}</th></tr>
    </thead>
    <tbody>
      <tr v-for="row in rows" :key="row.id" @click="$emit('row-click', row)">
        <td v-for="c in columns" :key="c.key">{{ (row as Record<string, unknown>)[c.key] ?? '—' }}</td>
      </tr>
      <tr v-if="rows.length === 0"><td :colspan="columns.length" class="muted" style="text-align:center">暂无数据</td></tr>
    </tbody>
  </table>
</template>
