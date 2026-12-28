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
  background: radial-gradient(ellipse at 50% 30%, #173536, #0a1218 75%);
}
</style>
