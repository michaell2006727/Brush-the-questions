<script setup lang="ts">
import type { QuestionTable } from './auth'

defineProps<{ table: QuestionTable }>()
</script>

<template>
  <div class="table-scroll">
    <table aria-label="原题表格">
      <tbody>
        <tr v-for="(row, rowIndex) in table.rows" :key="rowIndex">
          <td v-for="(cell, columnIndex) in row" :key="columnIndex">
            {{table.blanks?.some(blank => blank.row === rowIndex + 1 && blank.column === columnIndex + 1) ? '____' : cell}}
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.table-scroll { overflow: auto; max-width: 100%; }
table { border-collapse: collapse; font-size: 14px; white-space: pre-wrap; }
td { border: 1px solid #a3a7b0; padding: 6px 8px; min-width: 2.5rem; vertical-align: top; }
</style>
