<script setup lang="ts">
import ReminderCard from '../../components/ReminderCard.vue'
</script>

<template>
  <div class="mask">
    <ReminderCard />
  </div>
</template>

<style scoped>
.mask {
  width: 100%;
  height: 100%;
  display: grid;
  place-items: center;
  background: rgba(0, 0, 0, 0.72);
  backdrop-filter: blur(8px);
}
</style>
